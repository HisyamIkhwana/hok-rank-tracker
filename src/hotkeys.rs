use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, HOT_KEY_MODIFIERS, VK_F1, VK_F2, VK_F3, VK_F4, VK_F5, VK_F6,
};
use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};

use crate::model::{save_state, SharedState};

#[derive(Clone, Copy)]
enum HotAction {
    WinOne,
    WinTwo,
    WinThree,
    LossOne,
    LossProtected,
    ResetStats,
}

pub fn start(shared: SharedState) {
    std::thread::spawn(move || unsafe {
        let bindings: [(u32, u32, HotAction); 6] = [
            (1, VK_F1.0 as u32, HotAction::WinOne),
            (2, VK_F2.0 as u32, HotAction::WinTwo),
            (3, VK_F3.0 as u32, HotAction::WinThree),
            (4, VK_F4.0 as u32, HotAction::LossOne),
            (5, VK_F5.0 as u32, HotAction::LossProtected),
            (6, VK_F6.0 as u32, HotAction::ResetStats),
        ];

        for (id, key, _) in bindings {
            let _ = RegisterHotKey(None, id as i32, HOT_KEY_MODIFIERS(0), key);
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message != WM_HOTKEY {
                continue;
            }
            let id = msg.wParam.0 as u32;
            let Some((_, _, action)) = bindings.iter().find(|(hotkey_id, _, _)| *hotkey_id == id)
            else {
                continue;
            };
            let mut state = shared.write().unwrap();
            match action {
                HotAction::WinOne => state.apply(true, 1),
                HotAction::WinTwo => state.apply(true, 2),
                HotAction::WinThree => state.apply(true, 3),
                HotAction::LossOne => state.apply(false, -1),
                HotAction::LossProtected => state.apply(false, 0),
                HotAction::ResetStats => state.reset_stats(),
            }
            save_state(&state);
        }
    });
}
