//! Minimal sandboxed Typst world: one template, one JSON data file and the
//! embedded fonts. No file system, no packages, no network.

use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};

/// Template "classic-1" (Typst source).
pub const TEMPLATE: &str = include_str!("../template/classic.typ");

/// Embedded Inter fonts (OFL, see `fonts/LICENSE.txt`).
const FONTS: &[&[u8]] = &[
    include_bytes!("../fonts/Inter-Regular.ttf"),
    include_bytes!("../fonts/Inter-SemiBold.ttf"),
    include_bytes!("../fonts/Inter-Bold.ttf"),
];

/// Loads the embedded fonts; empty when they cannot be parsed.
pub fn load_fonts() -> Vec<Font> {
    FONTS.iter().flat_map(|data| Font::iter(Bytes::new(*data))).collect()
}

fn file_id(path: &str) -> FileId {
    let vpath = VirtualPath::new(path).expect("static virtual path");
    FileId::new(RootedPath::new(VirtualRoot::Project, vpath))
}

/// A world holding the template as main source and the resume as `/data.json`.
pub struct ResumeWorld {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    main: Source,
    data_id: FileId,
    data: Bytes,
}

impl ResumeWorld {
    /// Creates the world for one document serialized as JSON.
    pub fn new(fonts: Vec<Font>, data_json: Vec<u8>) -> Self {
        let main_id = file_id("/main.typ");
        ResumeWorld {
            library: LazyHash::new(Library::default()),
            book: LazyHash::new(FontBook::from_fonts(&fonts)),
            fonts,
            main: Source::new(main_id, TEMPLATE.to_string()),
            data_id: file_id("/data.json"),
            data: Bytes::new(data_json),
        }
    }
}

impl World for ResumeWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }

    fn main(&self) -> FileId {
        self.main.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main.id() {
            Ok(self.main.clone())
        } else {
            Err(not_found(id))
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.data_id {
            Ok(self.data.clone())
        } else if id == self.main.id() {
            Ok(Bytes::from_string(self.main.clone()))
        } else {
            Err(not_found(id))
        }
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index).cloned()
    }

    /// Reproducible output: the template never needs the date.
    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        None
    }
}

fn not_found(id: FileId) -> FileError {
    FileError::NotFound(id.vpath().get_without_slash().into())
}
