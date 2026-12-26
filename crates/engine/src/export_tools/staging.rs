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
    /// Refuses a destination that cannot be replaced before any frame is rendered.
    pub(super) fn prepare(settings: &mut ExportSettings) -> Result<Option<Self>, String> {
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
        let stage = Self::create(settings).map_err(|e| format!("I/O: cannot stage export to {}: {e}", settings.path))?;
        check_destination(Path::new(&stage.destination)).map_err(|e| format!("could not publish {}: {e}", stage.destination))?;
        Ok(Some(stage))
    }

    fn create(settings: &mut ExportSettings) -> io::Result<Self> {
        let target = Path::new(&settings.path);
        let parent = target.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let name = target.file_name().ok_or_else(|| io::Error::other("missing export file name"))?;
        let dir = tempfile::Builder::new().prefix(".fc-").tempdir_in(parent)?;
        // Preserve the extension (notably .aac versus .m4a).
        let media = dir.path().join(name);
        let path = media.to_str().ok_or_else(|| io::Error::other("invalid export staging path"))?;
        let destination = std::mem::replace(&mut settings.path, path.to_owned());
        Ok(Self { dir, destination, media, captions: None })
    }

    /// Return the final path to the client, keeping the temporary one private.
    pub(super) fn captions(&mut self, path: &str) -> io::Result<String> {
        let staged = Path::new(path);
        let name = staged.file_name().ok_or_else(|| io::Error::other("missing caption file name"))?;
        let dest = Path::new(&self.destination).with_file_name(name);
        check_destination(&dest)?;
        let final_name = dest.to_string_lossy().into_owned();
        self.captions = Some((staged.to_owned(), dest));
        Ok(final_name)
    }

    pub(super) fn publish(self, mut report: Report, progress: &Progress) -> Result<Report, String> {
        let cancelled = |e: &io::Error| e.kind() == io::ErrorKind::Interrupted && progress.cancel.load(Ordering::Relaxed);
        // An output that did not reach the disk is not worth keeping.
        self.flush(progress).map_err(|e| if cancelled(&e) { "cancelled".to_string() } else { format!("could not publish {}: {e}", self.destination) })?;
        match self.commit(progress) {
            Ok(()) => {
                report.path = self.destination;
                Ok(report)
            }
            Err(e) if cancelled(&e) => Err("cancelled".to_string()),
            // The render is complete and may have taken hours: leave it for the user to move.
            Err(e) => {
                let _ = self.dir.keep();
                Err(format!("could not publish {}: {e}. The finished export was kept at {}", self.destination, self.media.display()))
            }
        }
    }

    /// Flush the completed output before touching either original.
    fn flush(&self, progress: &Progress) -> io::Result<()> {
        check_cancel(progress)?;
        let file = fs::OpenOptions::new().write(true).open(&self.media)?;
        if let Err(e) = file.sync_all()
            && !filmcraft_format::atomic::is_unsupported(&e)
        {
            return Err(e);
        }
        Ok(())
    }

    fn commit(&self, progress: &Progress) -> io::Result<()> {
        // Two simultaneous exports may share a caption name even with different
        // video extensions. Serialize only the final swap, never the encode.
        static PUBLISH: Mutex<()> = Mutex::new(());
        let _guard = PUBLISH.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let target = Path::new(&self.destination);
        preserve_permissions(&self.media, target)?;
        check_cancel(progress)?;
        let Some((staged, captions)) = &self.captions else {
            return fs::rename(&self.media, target);
        };
        install_pair(self.dir.path(), staged, captions, progress, || fs::rename(&self.media, target))
    }
}

fn install_pair(dir: &Path, staged: &Path, captions: &Path, progress: &Progress, install_media: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
    let backup = dir.join("previous-caption");
    let existed = preserve_permissions(staged, captions)?;
    if existed {
        fs::copy(captions, &backup)?;
    }
    check_cancel(progress)?;
    fs::rename(staged, captions)?;
    // Once the swap begins, finish both renames or undo the first one.
    if let Err(error) = install_media() {
        // Put the new captions back beside the finished movie, which the caller keeps.
        let undo = fs::rename(captions, staged).and_then(|()| if existed { fs::rename(&backup, captions) } else { Ok(()) });
        if let Err(rollback) = undo {
            return Err(io::Error::other(format!("{error}. Could not restore {}: {rollback}. Recovery files: {}", captions.display(), dir.display())));
        }
        return Err(error);
    }
    Ok(())
}

fn check_cancel(progress: &Progress) -> io::Result<()> {
    if progress.cancel.load(Ordering::Relaxed) { Err(io::ErrorKind::Interrupted.into()) } else { Ok(()) }
}

/// Whether a finished export could take the place of `destination` now.
fn check_destination(destination: &Path) -> io::Result<()> {
    if replaceable(destination)?.is_some() {
        check_unlocked(destination)?;
    }
    Ok(())
}

/// Windows refuses to replace a file that another program, such as a player, holds open without
/// sharing deletion. Asking for the same access finds that out before the render.
#[cfg(windows)]
fn check_unlocked(destination: &Path) -> io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    const DELETE: u32 = 0x0001_0000;
    fs::OpenOptions::new().access_mode(DELETE).open(destination).map(drop)
}

#[cfg(not(windows))]
fn check_unlocked(_: &Path) -> io::Result<()> {
    Ok(())
}

/// On a replacement the new file should not have broader access than the old one.
fn preserve_permissions(staged: &Path, destination: &Path) -> io::Result<bool> {
    let Some(permissions) = replaceable(destination)? else { return Ok(false) };
    fs::set_permissions(staged, permissions)?;
    Ok(true)
}

/// The permissions of the file at `destination`, `None` when nothing is there. Non-files and
/// read-only files are refused.
fn replaceable(destination: &Path) -> io::Result<Option<fs::Permissions>> {
    match destination.symlink_metadata() {
        Ok(metadata) if metadata.is_file() && !metadata.permissions().readonly() => Ok(Some(metadata.permissions())),
        Ok(_) => Err(io::Error::new(io::ErrorKind::PermissionDenied, format!("cannot replace {}", destination.display()))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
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
            let error = install_pair(dir.path(), &staged, &dest, &Progress::default(), || {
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
            assert_eq!(fs::read(&staged).unwrap(), b"replacement", "the new captions stay beside the finished movie");
        }
    }

    /// The destination can become unusable during a long render: the finished files must survive.
    #[test]
    fn a_destination_blocked_during_the_render_keeps_the_finished_files() {
        let root = tempfile::tempdir().unwrap();
        let movie = root.path().join("cut.mp4");
        let mut settings = ExportSettings { path: movie.to_string_lossy().into_owned(), ..Default::default() };
        let mut stage = Stage::prepare(&mut settings).unwrap().unwrap();
        let media = stage.media.clone();
        let captions = media.with_extension("srt");
        fs::write(&media, b"finished movie").unwrap();
        fs::write(&captions, b"finished captions").unwrap();
        stage.captions(captions.to_str().unwrap()).unwrap();
        fs::create_dir(&movie).unwrap();
        let error = stage.publish(Report::default(), &Progress::default()).unwrap_err();
        assert!(error.contains(&media.display().to_string()), "{error}");
        assert_eq!(fs::read(&media).unwrap(), b"finished movie");
        assert_eq!(fs::read(&captions).unwrap(), b"finished captions");
        assert!(!movie.with_extension("srt").exists());
    }
}
