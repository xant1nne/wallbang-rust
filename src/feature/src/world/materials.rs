// Config block: Source 2 beta backend; hooks install lazily on the render thread.
// Native offsets and ABI aliases remain in beta/src/{native,kv3}.rs.
use parking_lot::Mutex;
use wallbang_core::state::GameState;
pub use wallbang_world_beta::installed;
use wallbang_world_beta::UpdateError;

static LAST_ERROR: Mutex<Option<UpdateError>> = Mutex::new(None);

pub fn sync_settings(state: &GameState) {
    // The host calls this from its initialized Present/render callback.
    *LAST_ERROR.lock() = unsafe { wallbang_world_beta::sync_settings(state) }.err();
}

pub fn diag_summary() -> String {
    format!(
        "{} last_error={:?}",
        wallbang_world_beta::diag_summary(),
        *LAST_ERROR.lock()
    )
}

pub fn shutdown() {
    // Host shutdown runs while the game modules are still mapped.
    *LAST_ERROR.lock() = unsafe { wallbang_world_beta::shutdown() }.err();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_host_settings_reach_beta_without_installing_hooks() {
        let state = GameState::new();
        sync_settings(&state);
        assert!(!installed());
        let diagnostic = diag_summary();
        assert!(diagnostic.contains("beta enabled=false"));
        assert!(diagnostic.contains("last_error=None"));
        shutdown();
    }
}
