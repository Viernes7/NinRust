//! Recently played games: index file and last-frame thumbnails for the
//! start screen.

mod store;
mod thumb;

#[cfg(test)]
mod tests_store;
#[cfg(test)]
mod tests_thumb;

pub use store::{MAX_RECENT, RecentEntry, RecentList, exists};
pub use thumb::{MAX_THUMB_WIDTH, ThumbImage, load_thumb, save_thumb, thumb_path};
