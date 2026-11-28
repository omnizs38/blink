//! What a result row does when it is opened.

use crate::indexer::AppEntry;
use crate::plugins::system::SystemCommand;

#[derive(Clone, Debug)]
pub enum Action {
    /// Start an indexed application.
    App(AppEntry),
    /// Put a calculator result on the clipboard.
    Copy(String),
    /// Open a URL in the default browser.
    OpenUrl(String),
    /// Lock, suspend, restart, reload or quit.
    System(SystemCommand),
}
