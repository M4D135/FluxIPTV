//! Single selection, called from the desktop UI thread. Cancellation leaves the source intact.
const EXTENSIONS: &str =
    "m3u m3u8 mp4 m4v mkv webm avi mov mpeg mpg ts m2ts mts ogv 3gp wmv flv vob";
const FAILED: &str = "Impossible d’ouvrir le sélecteur. Saisissez le chemin manuellement.";

#[cfg(target_os = "macos")]
pub(super) fn pick(folder: bool) -> Result<Option<String>, String> {
    use objc2::{class, msg_send, msg_send_id, rc::Retained, runtime::AnyObject};
    use objc2_foundation::{NSArray, NSString};

    // NSOpenPanel is main-thread only. Copy the native path before draining the pool.
    objc2::rc::autoreleasepool(|_| unsafe {
        let main: bool = msg_send![class!(NSThread), isMainThread];
        if !main {
            return Err(FAILED.into());
        }
        let panel: Retained<AnyObject> = msg_send_id![class!(NSOpenPanel), openPanel];
        let _: () = msg_send![&*panel, setCanChooseDirectories: folder];
        let _: () = msg_send![&*panel, setCanChooseFiles: !folder];
        let _: () = msg_send![&*panel, setAllowsMultipleSelection: false];
        if !folder {
            let extensions: Vec<_> = EXTENSIONS
                .split_whitespace()
                .map(NSString::from_str)
                .collect();
            let types = NSArray::from_id_slice(&extensions);
            let _: () = msg_send![&*panel, setAllowedFileTypes: &*types];
        }
        let response: isize = msg_send![&*panel, runModal];
        match response {
            0 => Ok(None),
            1 => {
                let url: Option<Retained<AnyObject>> = msg_send_id![&*panel, URL];
                let url = url.ok_or(FAILED)?;
                let path: Option<Retained<NSString>> = msg_send_id![&*url, path];
                Ok(Some(path.ok_or(FAILED)?.to_string()))
            }
            _ => Err(FAILED.into()),
        }
    })
}

#[cfg(windows)]
pub(super) fn pick(folder: bool) -> Result<Option<String>, String> {
    use std::{ffi::c_void, ptr::null_mut};
    use windows_sys::core::{IUnknown_Vtbl, GUID, HRESULT};
    type Ptr = *mut c_void;

    // The enabled windows-sys features include IUnknown but not the shell dialogs.
    // These are the prefixes of IFileDialog and IShellItem through the last methods used.
    #[repr(C)]
    struct Dialog {
        base: IUnknown_Vtbl,
        show: unsafe extern "system" fn(Ptr, Ptr) -> HRESULT,
        set_file_types: unsafe extern "system" fn(Ptr, u32, *const Filter) -> HRESULT,
        _index_and_events: [usize; 4],
        set_options: unsafe extern "system" fn(Ptr, u32) -> HRESULT,
        get_options: unsafe extern "system" fn(Ptr, *mut u32) -> HRESULT,
        _folders_and_labels: [usize; 9],
        get_result: unsafe extern "system" fn(Ptr, *mut Ptr) -> HRESULT,
    }
    #[repr(C)]
    struct Filter {
        label: *const u16,
        pattern: *const u16,
    }
    #[repr(C)]
    struct Item {
        base: IUnknown_Vtbl,
        _bind_and_parent: [usize; 2],
        get_display_name: unsafe extern "system" fn(Ptr, i32, *mut *mut u16) -> HRESULT,
    }
    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(reserved: Ptr, mode: u32) -> HRESULT;
        fn CoUninitialize();
        fn CoCreateInstance(
            class: *const GUID,
            outer: Ptr,
            context: u32,
            iid: *const GUID,
            result: *mut Ptr,
        ) -> HRESULT;
        fn CoTaskMemFree(data: Ptr);
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetActiveWindow() -> Ptr;
    }
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }
    struct Interface(Ptr);
    impl Drop for Interface {
        fn drop(&mut self) {
            unsafe {
                let base = &**self.0.cast::<*const IUnknown_Vtbl>();
                (base.Release)(self.0);
            }
        }
    }
    fn check(result: HRESULT) -> Result<(), String> {
        if result < 0 {
            Err(FAILED.into())
        } else {
            Ok(())
        }
    }
    const CLASS: GUID = GUID::from_u128(0xdc1c5a9c_e88a_4dde_a5a1_60f82a20aef7);
    const IID: GUID = GUID::from_u128(0xd57c7288_d4ad_4768_be02_9d969532d960);
    const CANCELLED: HRESULT = 0x800704c7u32 as i32;
    const FILE_PATH: i32 = 0x80058000u32 as i32;
    // COM owns each interface until Release. The UTF-16 result is separately allocated.
    unsafe {
        check(CoInitializeEx(null_mut(), 2))?; // COINIT_APARTMENTTHREADED
        let _apartment = Apartment;
        let mut raw = null_mut();
        check(CoCreateInstance(&CLASS, null_mut(), 1, &IID, &mut raw))?;
        let dialog = Interface(raw);
        let api = &**raw.cast::<*const Dialog>();
        let mut flags = 0;
        check((api.get_options)(dialog.0, &mut flags))?;
        // FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR | FOS_PATHMUSTEXIST | FOS_DONTADDTORECENT
        flags |= 0x40 | 8 | 0x800 | 0x02000000;
        flags |= if folder { 0x20 } else { 0x1000 }; // PICKFOLDERS or FILEMUSTEXIST
        check((api.set_options)(dialog.0, flags))?;
        let pattern = format!("*.{}\0", EXTENSIONS.replace(' ', ";*."))
            .encode_utf16()
            .collect::<Vec<_>>();
        let filter = Filter {
            label: windows_sys::w!("Vidéos et listes M3U"),
            pattern: pattern.as_ptr(),
        };
        if !folder {
            check((api.set_file_types)(dialog.0, 1, &filter))?;
        }
        let status = (api.show)(dialog.0, GetActiveWindow());
        if status == CANCELLED {
            return Ok(None);
        }
        check(status)?;
        let mut selected = null_mut();
        check((api.get_result)(dialog.0, &mut selected))?;
        let item = Interface(selected);
        let api = &**selected.cast::<*const Item>();
        let mut text = null_mut();
        check((api.get_display_name)(item.0, FILE_PATH, &mut text))?;
        let mut len = 0;
        while *text.add(len) != 0 {
            len += 1;
        }
        let path = String::from_utf16(std::slice::from_raw_parts(text, len));
        CoTaskMemFree(text.cast());
        path.map(Some)
            .map_err(|_| "Chemin Windows invalide.".into())
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub(super) fn pick(folder: bool) -> Result<Option<String>, String> {
    use std::{io::ErrorKind, process::Command};
    let patterns = format!("*.{}", EXTENSIONS.replace(' ', " *."));
    for program in ["zenity", "kdialog"] {
        let mut dialog = Command::new(program);
        if program == "zenity" {
            dialog.arg("--file-selection");
            if folder {
                dialog.arg("--directory");
            } else {
                dialog.arg(format!("--file-filter=Vidéos et listes M3U | {patterns}"));
                dialog.arg("--file-filter=Tous les fichiers | *");
            }
        } else if folder {
            dialog.arg("--getexistingdirectory");
        } else {
            dialog.args([
                "--getopenfilename",
                "",
                &format!("Vidéos et listes M3U ({patterns})\nTous les fichiers (*)"),
            ]);
        }
        let output = match dialog.output() {
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(_) => return Err(FAILED.into()),
            Ok(output) => output,
        };
        return match output.status.code() {
            Some(1) => Ok(None),
            Some(0) => {
                let path = String::from_utf8(output.stdout).map_err(|_| "Chemin non UTF-8.")?;
                let path = path.strip_suffix('\n').unwrap_or(&path);
                if path.is_empty() {
                    Ok(None)
                } else {
                    Ok(Some(path.into()))
                }
            }
            _ => Err(FAILED.into()),
        };
    }
    Err("Installez Zenity ou KDialog, ou saisissez le chemin manuellement.".into())
}
