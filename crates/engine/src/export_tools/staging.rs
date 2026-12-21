//! Single-file exports on disk. Keep the original destination intact until the
//! encoder, muxer and caption writer have all finished. The staging directory
//! lives next to the destination so publishing never crosses filesystems.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::Ordering;

use filmcraft_export::{ExportSettings, Format, Progress, Report};
use tempfile::TempDir;

pub(super) struct Stage {
    dir: TempDir,
    destination: String,
    media: PathBuf,
    captions: Option<(PathBuf, PathBuf)>,
}

impl Stage {
    pub(super) fn prepare(settings: &mut ExportSettings) -> io::Result<Option<Self>> {
        // A host sink and a caller-reserved handle already own publication.
        // A bin job must still create every name exclusively. Numbered stills
        // and OP-Atom have multiple independent media files.
        if settings.sink.is_some()
            || settings.output_file.is_some()
            || settings.exclusive_output
            || settings.is_image_sequence()
            || settings.format == Format::MxfOpAtom
        {
            return Ok(None);
        }
        let target = Path::new(&settings.path);
        let parent = target.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let name = target.file_name().ok_or_else(|| io::Error::other("missing export file name"))?;
        let dir = tempfile::Builder::new().prefix(".fc-").tempdir_in(parent)?;
        // Preserve the extension (notably .aac versus .m4a).
        let media = dir.path().join(name);
        let path = media.to_str().ok_or_else(|| io::Error::other("invalid export staging path"))?;
        let destination = std::mem::replace(&mut settings.path, path.to_owned());
        Ok(Some(Self { dir, destination, media, captions: None }))
    }

    /// Return the final path to the client, keeping the temporary one private.
    pub(super) fn captions(&mut self, path: &str) -> io::Result<String> {
        let staged = Path::new(path);
        let name = staged.file_name().ok_or_else(|| io::Error::other("missing caption file name"))?;
        let dest = Path::new(&self.destination).with_file_name(name);
        let final_name = dest.to_string_lossy().into_owned();
        self.captions = Some((staged.to_owned(), dest));
        Ok(final_name)
    }

    pub(super) fn publish(self, mut report: Report, progress: &Progress) -> Result<Report, String> {
        let target = self.destination.clone();
        self.commit(progress).map_err(|e| {
            if e.kind() == io::ErrorKind::Interrupted && progress.cancel.load(Ordering::Relaxed) {
                "cancelled".to_string()
            } else {
                format!("could not publish {target}: {e}")
            }
        })?;
        report.path = target;
        Ok(report)
    }

    fn commit(self, progress: &Progress) -> io::Result<()> {
        // Flush the completed output before touching either original.
        check_cancel(progress)?;
        let file = fs::OpenOptions::new().write(true).open(&self.media)?;
        if let Err(e) = file.sync_all()
            && !filmcraft_format::atomic::is_unsupported(&e)
        {
            return Err(e);
        }
        drop(file);
        // Two simultaneous exports may share a caption name even with different
        // video extensions. Serialize only the final swap, never the encode.
        static PUBLISH: Mutex<()> = Mutex::new(());
        let _guard = PUBLISH.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let target = Path::new(&self.destination);
        preserve_permissions(&self.media, target)?;
        check_cancel(progress)?;
        let Some((staged, captions)) = self.captions else {
            return fs::rename(self.media, target);
        };
        install_pair(self.dir, &staged, &captions, progress, || fs::rename(self.media, target))
    }
}

fn install_pair(dir: TempDir, staged: &Path, captions: &Path, progress: &Progress, install_media: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
    let backup = dir.path().join("previous-caption");
    let existed = preserve_permissions(staged, captions)?;
    if existed {
        fs::copy(captions, &backup)?;
    }
    check_cancel(progress)?;
    fs::rename(staged, captions)?;
    // Once the swap begins, finish both renames or undo the first one.
    if let Err(error) = install_media() {
        let undo = if existed { fs::rename(&backup, captions) } else { fs::remove_file(captions) };
        if let Err(rollback) = undo {
            let kept = dir.keep();
            return Err(io::Error::other(format!("{error}. Could not restore {}: {rollback}. Recovery files: {}", captions.display(), kept.display())));
        }
        return Err(error);
    }
    Ok(())
}

fn check_cancel(progress: &Progress) -> io::Result<()> {
    if progress.cancel.load(Ordering::Relaxed) { Err(io::ErrorKind::Interrupted.into()) } else { Ok(()) }
}

/// Reject non-files and read-only destinations. On a replacement the new
/// file should not have broader access than the old one.
fn preserve_permissions(staged: &Path, destination: &Path) -> io::Result<bool> {
    match destination.symlink_metadata() {
        Ok(metadata) if metadata.is_file() && !metadata.permissions().readonly() => {
            fs::set_permissions(staged, metadata.permissions())?;
            Ok(true)
        }
        Ok(_) => Err(io::Error::new(io::ErrorKind::PermissionDenied, format!("cannot replace {}", destination.display()))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelled_after_writing_leaves_both_originals_and_no_staging_directory() {
        let root = tempfile::tempdir().unwrap();
        let movie = root.path().join("cut.mp4");
        let subtitle = movie.with_extension("srt");
        fs::write(&movie, b"movie").unwrap();
        fs::write(&subtitle, b"captions").unwrap();
        let mut settings = ExportSettings { path: movie.to_string_lossy().into_owned(), ..Default::default() };
        let mut stage = Stage::prepare(&mut settings).unwrap().unwrap();
        fs::write(&settings.path, b"partial").unwrap();
        let temp_caption = stage.media.with_extension("srt");
        fs::write(&temp_caption, b"new").unwrap();
        stage.captions(temp_caption.to_str().unwrap()).unwrap();
        let progress = Progress::default();
        progress.cancel.store(true, Ordering::Relaxed);
        assert_eq!(stage.publish(Report::default(), &progress).unwrap_err(), "cancelled");
        assert_eq!(fs::read(movie).unwrap(), b"movie");
        assert_eq!(fs::read(subtitle).unwrap(), b"captions");
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 2);
    }

    #[test]
    fn failed_movie_rename_rolls_back_old_and_new_captions() {
        for existed in [true, false] {
            let root = tempfile::tempdir().unwrap();
            let dir = tempfile::tempdir_in(root.path()).unwrap();
            let dest = root.path().join("output.vtt");
            let staged = dir.path().join("output.vtt");
            if existed {
                fs::write(&dest, b"original").unwrap();
            }
            fs::write(&staged, b"replacement").unwrap();
            let error = install_pair(dir, &staged, &dest, &Progress::default(), || {
                assert_eq!(fs::read(&dest).unwrap(), b"replacement");
                Err(io::ErrorKind::PermissionDenied.into())
            })
            .unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
            if existed {
                assert_eq!(fs::read(&dest).unwrap(), b"original");
            } else {
                assert!(!dest.exists());
            }
            assert!(!staged.parent().unwrap().exists());
        }
    }
}
