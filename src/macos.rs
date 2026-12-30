use std::path::PathBuf;

gpui_kit::actions!(axon, [Quit]);

pub fn install_menu(cx: &mut gpui_kit::App) {
    use gpui_kit::{KeyBinding, Menu, MenuItem};
    cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
    cx.set_menus([Menu::new("AXON").items([MenuItem::action("Quit AXON", Quit)])]);
}

/// Resolve helpers relative to the running app, even after Finder moves it.
pub fn contents() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let bin = exe.parent()?;
    if !bin.ends_with("Contents/MacOS") {
        return None;
    }
    Some(bin.parent()?.to_owned())
}

pub fn resident_kib(pid: u64) -> Option<u64> {
    let pid = i32::try_from(pid).ok().filter(|&p| p > 0)?;
    let mut info = std::mem::MaybeUninit::<libc::proc_taskinfo>::uninit();
    let size = size_of::<libc::proc_taskinfo>() as i32;
    // SAFETY: PROC_PIDTASKINFO writes at most `size` bytes into the matching
    // struct. A short read (including a kernel that just exited) is discarded.
    unsafe {
        let n = libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTASKINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        );
        (n == size).then(|| info.assume_init().pti_resident_size / 1024)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resident_memory_needs_a_live_pid() {
        assert!(resident_kib(std::process::id().into()).is_some_and(|n| n > 0));
        assert_eq!(resident_kib(0), None);
        assert_eq!(resident_kib(u64::MAX), None);
    }
}
