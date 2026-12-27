//! Keeping audio on time under load: threads that carry sound are scheduled
//! as audio threads, and Windows is told not to slow the process down when
//! its window is out of sight. Both do nothing on other systems.

/// Registers the calling thread with Windows' scheduler for audio (MMCSS).
/// Cheap and free of allocations after the first call, so a device callback
/// may call it every time.
pub(crate) fn audio_thread() {
    #[cfg(windows)]
    {
        use windows::core::w;
        use windows::Win32::System::Threading::{
            AvSetMmThreadCharacteristicsW, GetCurrentThread, SetThreadPriority,
            THREAD_PRIORITY_TIME_CRITICAL,
        };
        thread_local!(static DONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
        if DONE.replace(true) {
            return;
        }
        let mut task = 0u32;
        // SAFETY: both calls only change the scheduling of this thread; the
        // registration ends with the thread.
        unsafe {
            if AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut task).is_err() {
                let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
            }
        }
    }
}

/// Opts the process out of Windows' power throttling, which otherwise may
/// hold back a minimised or hidden program. Call once at start-up.
pub fn keep_full_speed() {
    #[cfg(windows)]
    {
        use windows::Win32::System::Threading::{
            GetCurrentProcess, ProcessPowerThrottling, SetProcessInformation,
            PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            PROCESS_POWER_THROTTLING_STATE,
        };
        // "Controlled by us, and off."
        let state = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            StateMask: 0,
        };
        // SAFETY: the pointer and size describe `state`, which outlives the call.
        unsafe {
            let _ = SetProcessInformation(
                GetCurrentProcess(),
                ProcessPowerThrottling,
                std::ptr::from_ref(&state).cast(),
                size_of_val(&state) as u32,
            );
        }
    }
}
