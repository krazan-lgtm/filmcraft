//! What an export would write over. A file the project uses is refused: the export reads it while it renders, and the
//! user would lose the original. For any other file the interface asks first ([`replaced_by_export`]); commands that
//! name a `path` replace it, as before.

use std::path::{Path, PathBuf};

use filmcraft_export::{ExportSettings, Format};
use filmcraft_project::{ItemId, MediaRef, Project};
use serde_json::Value;

use crate::commands::has_seq;
use crate::{EngineError, Result, Session};

/// The most audio channels an OP-Atom export writes a file for.
const OP_ATOM_CHANNELS: usize = 64;

/// The files on disk the project's media items use: originals and proxies.
fn media_files(project: &Project) -> impl Iterator<Item = &str> {
    project.items.values().filter_map(|item| item.as_media()).flat_map(|clip| std::iter::once(&clip.media).chain(clip.proxy.as_ref())).filter_map(|media| {
        match media {
            MediaRef::File { path } => Some(path.as_str()),
            MediaRef::Generator(_) => None,
        }
    })
}

/// The same file under one name, whatever links, `..` or letter case it was given with.
fn real(path: &Path) -> Option<PathBuf> {
    std::fs::canonicalize(path).ok()
}

/// Whether `name` is a still of the image sequence exported to `output`: its stem, digits, its extension.
fn is_still_of(output: &Path, name: &Path) -> bool {
    let text = |part: Option<&std::ffi::OsStr>| part.map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
    let (stem, ext) = (text(output.file_stem()), text(output.extension()));
    let digits = text(name.file_stem()).strip_prefix(&stem).is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()));
    digits && text(name.extension()) == ext
}

/// The media file of `project` that an export with `settings` would write over.
fn used_media(project: &Project, settings: &ExportSettings) -> Option<String> {
    let output = Path::new(&settings.path);
    if settings.is_image_sequence() {
        let dir = real(output.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new(".")))?;
        return media_files(project)
            .find(|media| real(Path::new(media)).is_some_and(|file| file.parent() == Some(dir.as_path()) && is_still_of(output, &file)))
            .map(str::to_string);
    }
    let mut outputs = vec![settings.path.clone()];
    if settings.format == Format::MxfOpAtom {
        outputs.extend(filmcraft_export::opatom_audio_paths(&settings.path, OP_ATOM_CHANNELS));
    }
    let files: Vec<PathBuf> = outputs.iter().filter_map(|path| real(Path::new(path))).collect();
    // the plain names too: a host without a file system (the web) has no real paths
    media_files(project)
        .find(|media| outputs.iter().any(|path| path == media) || (!files.is_empty() && real(Path::new(media)).is_some_and(|file| files.contains(&file))))
        .map(str::to_string)
}

/// Refuses an export that would write over a file one of `projects` uses.
pub(super) fn refuse_media(projects: [&Project; 2], settings: &ExportSettings) -> Result<()> {
    match projects.into_iter().find_map(|project| used_media(project, settings)) {
        Some(path) => Err(EngineError::Other(format!("{path} is used in this project, and the export would replace it: choose another name or folder"))),
        None => Ok(()),
    }
}

/// What the export these `file.exportMedia` parameters describe would write over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Replaced {
    /// A file the project uses: the export would be refused.
    Media(String),
    /// Another file, which the export replaces.
    File(String),
}

/// See [`Replaced`]. `None` when nothing is there, or the parameters don't make an export (running it says why).
pub fn replaced_by_export(s: &Session, p: &Value) -> Option<Replaced> {
    if !matches!(has_seq(s), Ok(())) {
        return None;
    }
    let cmd = "file.exportMedia";
    let seq: ItemId = super::sequence_param(s, p, cmd).ok()?;
    let (_, mut settings) = super::settings_from_params(s, p, cmd).ok()?;
    settings.path = super::output_path(s, p, seq, &settings, None);
    if let Some(path) = used_media(&s.project, &settings) {
        return Some(Replaced::Media(path));
    }
    if super::output_occupied(s, &settings.path, settings.format) {
        return Some(Replaced::File(settings.path));
    }
    let kind = settings.caption_sidecar.as_deref()?;
    let sidecar = super::sidecar_path(&settings.path, kind, filmcraft_captions::Format::from_name(kind)?);
    super::output_occupied(s, &sidecar, settings.format).then_some(Replaced::File(sidecar))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A project in `dir` with a sequence made from `clip.wav`, a real file there.
    fn project(dir: &Path) -> (Session, String) {
        let mut s = Session::default();
        s.execute("file.openDemoProject", json!({})).unwrap();
        let clip = dir.join("clip.wav").to_string_lossy().into_owned();
        s.execute("file.exportMedia", json!({"path": clip, "format": "wav", "range": "custom", "startSeconds": 0, "endSeconds": 1, "wait": true})).unwrap();
        s.execute("file.newProject", json!({"name": "p", "force": true})).unwrap();
        let item = s.execute("file.import", json!({"paths": [clip]})).unwrap()["items"][0].clone();
        s.execute("file.newSequenceFromClip", json!({"items": [item]})).unwrap();
        (s, clip)
    }

    /// The name FilmCraft itself suggests can be the original's: a sequence made from a clip has its name, and exports go
    /// beside the project. Every way to export leaves the original as it was, under any spelling of its path.
    #[test]
    fn an_export_never_replaces_media_of_the_project() {
        let dir = tempfile::tempdir().unwrap();
        let (mut s, clip) = project(dir.path());
        let before = std::fs::read(&clip).unwrap();
        let other = dir.path().join("sub").join("..").join("clip.wav").to_string_lossy().into_owned();
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        for path in [&clip, &other] {
            let params = json!({"path": path, "format": "wav", "wait": true});
            assert_eq!(replaced_by_export(&s, &params), Some(Replaced::Media(clip.clone())));
            for command in ["file.exportMedia", "export.quick", "export.queue.add"] {
                let error = s.execute(command, params.clone()).expect_err(command).to_string();
                assert!(error.contains("used in this project"), "{command}: {error}");
            }
        }
        assert_eq!(std::fs::read(&clip).unwrap(), before);
    }

    /// Another file is only reported, for the interface to ask; a free name is not.
    #[test]
    fn another_file_is_reported_and_can_be_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let (mut s, _) = project(dir.path());
        let path = dir.path().join("mix.wav").to_string_lossy().into_owned();
        let params = json!({"path": path, "format": "wav", "wait": true});
        assert_eq!(replaced_by_export(&s, &params), None);
        std::fs::write(&path, b"old").unwrap();
        assert_eq!(replaced_by_export(&s, &params), Some(Replaced::File(path.clone())));
        s.execute("file.exportMedia", params).unwrap();
        assert!(std::fs::metadata(&path).unwrap().len() > 3);
    }

    #[test]
    fn stills_of_a_sequence_are_told_by_their_numbers() {
        let out = Path::new("/a/shot.png");
        assert!(is_still_of(out, Path::new("/a/SHOT0012.PNG")));
        for other in ["/a/shot.png", "/a/shot_b01.png", "/a/shot001.tif", "/a/other001.png"] {
            assert!(!is_still_of(out, Path::new(other)), "{other}");
        }
    }
}
