/// Where the dictionaries that this version of ODict can read are hosted.
///
/// The path ends in the file format's generation. A release that changes the
/// compiled format in a way older releases cannot read moves to a new path,
/// so that the files older releases download stay as they are.
pub const DEFAULT_BASE_URL: &str = "https://dictionaries.odict.org/v4";

pub const DEFAULT_DICTIONARIES_DIR: &str = "dictionaries";
