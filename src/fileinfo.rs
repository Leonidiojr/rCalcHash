//! Informações do arquivo (datas, atributos, tipo) e ícone do Windows Explorer.

use std::path::Path;
use std::time::SystemTime;

pub struct FileDetails {
    pub name: String,
    pub extension: String,
    pub type_name: String,
    pub folder: String,
    pub full_path: String,
    pub size: u64,
    pub created: String,
    pub modified: String,
    pub accessed: String,
    pub attributes: String,
    pub error: Option<String>,
}

fn fmt_time(t: std::io::Result<SystemTime>) -> String {
    match t {
        Ok(t) => chrono::DateTime::<chrono::Local>::from(t).format("%d/%m/%Y %H:%M:%S").to_string(),
        Err(_) => "—".into(),
    }
}

/// Mensagem do sistema sem o sufixo técnico " (os error N)" e sem ponto final duplicado.
pub fn io_error_text(e: &std::io::Error) -> String {
    let s = e.to_string();
    let s = match s.rfind(" (os error ") {
        Some(i) => s[..i].to_string(),
        None => s,
    };
    s.trim().trim_end_matches('.').to_string()
}

/// 4727242752 -> "4.727.242.752"
pub fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

pub fn read_details(path: &Path) -> FileDetails {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let extension = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_else(|| "(sem extensão)".into());
    let folder = path.parent().map(|p| p.display().to_string()).unwrap_or_default();
    let mut d = FileDetails {
        name,
        extension,
        type_name: type_name(path).unwrap_or_else(|| "—".into()),
        folder,
        full_path: path.display().to_string(),
        size: 0,
        created: "—".into(),
        modified: "—".into(),
        accessed: "—".into(),
        attributes: "—".into(),
        error: None,
    };
    match std::fs::metadata(path) {
        Ok(m) => {
            d.size = m.len();
            d.created = fmt_time(m.created());
            d.modified = fmt_time(m.modified());
            d.accessed = fmt_time(m.accessed());
            d.attributes = attributes(&m);
        }
        Err(e) => d.error = Some(format!("Não foi possível ler o arquivo: {}.", io_error_text(&e))),
    }
    d
}

#[cfg(windows)]
fn attributes(m: &std::fs::Metadata) -> String {
    use std::os::windows::fs::MetadataExt;
    let a = m.file_attributes();
    let list: Vec<&str> = [
        (0x1, "Somente leitura"),
        (0x2, "Oculto"),
        (0x4, "Sistema"),
        (0x20, "Arquivo morto"),
        (0x800, "Compactado"),
        (0x4000, "Criptografado"),
        (0x1000, "Offline"),
    ]
    .iter()
    .filter(|(bit, _)| a & bit != 0)
    .map(|(_, n)| *n)
    .collect();
    if list.is_empty() { "Nenhum".into() } else { list.join(", ") }
}

#[cfg(not(windows))]
fn attributes(m: &std::fs::Metadata) -> String {
    if m.permissions().readonly() { "Somente leitura".into() } else { "Nenhum".into() }
}

// ---------------------------------------------------------------------------
// Windows Shell: tipo do arquivo e ícone
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod shell {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use windows_sys::core::GUID;
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    };
    use windows_sys::Win32::UI::Controls::{ImageList_GetIcon, ILD_TRANSPARENT};
    use windows_sys::Win32::UI::Shell::{
        SHGetFileInfoW, SHGetImageList, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_SYSICONINDEX,
        SHGFI_TYPENAME,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

    const SHIL_EXTRALARGE: i32 = 2; // 48x48
    const IID_IIMAGELIST: GUID = GUID {
        data1: 0x46EB5926,
        data2: 0x582E,
        data3: 0x4017,
        data4: [0x9F, 0xDF, 0xE8, 0x99, 0x8D, 0xAA, 0x09, 0x50],
    };

    fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
    }

    pub fn type_name(path: &Path) -> Option<String> {
        unsafe {
            let w = wide(path);
            let mut info: SHFILEINFOW = std::mem::zeroed();
            let r = SHGetFileInfoW(w.as_ptr(), 0, &mut info, std::mem::size_of::<SHFILEINFOW>() as u32, SHGFI_TYPENAME);
            if r == 0 {
                return None;
            }
            let len = info.szTypeName.iter().position(|&c| c == 0).unwrap_or(info.szTypeName.len());
            let s = String::from_utf16_lossy(&info.szTypeName[..len]);
            (!s.is_empty()).then_some(s)
        }
    }

    /// Ícone do arquivo como o Explorer mostra (48x48; 32x32 se não houver).
    pub fn icon_rgba(path: &Path) -> Option<(usize, usize, Vec<u8>)> {
        unsafe {
            let w = wide(path);
            let mut info: SHFILEINFOW = std::mem::zeroed();
            let size = std::mem::size_of::<SHFILEINFOW>() as u32;

            // 1) Tenta o ícone 48x48 pela lista de imagens do sistema
            if SHGetFileInfoW(w.as_ptr(), 0, &mut info, size, SHGFI_SYSICONINDEX) != 0 {
                let mut list: *mut c_void = std::ptr::null_mut();
                if SHGetImageList(SHIL_EXTRALARGE, &IID_IIMAGELIST, &mut list) >= 0 && !list.is_null() {
                    let hicon = ImageList_GetIcon(list as isize, info.iIcon, ILD_TRANSPARENT);
                    release(list);
                    if !hicon.is_null() {
                        let img = hicon_to_rgba(hicon);
                        DestroyIcon(hicon);
                        if img.is_some() {
                            return img;
                        }
                    }
                }
            }

            // 2) Alternativa: ícone grande 32x32
            let mut info: SHFILEINFOW = std::mem::zeroed();
            if SHGetFileInfoW(w.as_ptr(), 0, &mut info, size, SHGFI_ICON | SHGFI_LARGEICON) == 0 || info.hIcon.is_null() {
                return None;
            }
            let img = hicon_to_rgba(info.hIcon);
            DestroyIcon(info.hIcon);
            img
        }
    }

    /// IUnknown::Release (posição 2 da vtable)
    unsafe fn release(obj: *mut c_void) {
        let vtbl = *(obj as *const *const usize);
        let f: extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*vtbl.add(2));
        f(obj);
    }

    unsafe fn bitmap_bits(dc: *mut c_void, hbm: *mut c_void, w: i32, h: i32) -> Option<Vec<u8>> {
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -h; // de cima para baixo
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB;
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let lines = GetDIBits(dc, hbm, 0, h as u32, buf.as_mut_ptr() as *mut c_void, &mut bi, DIB_RGB_COLORS);
        (lines == h).then_some(buf)
    }

    unsafe fn hicon_to_rgba(hicon: HICON) -> Option<(usize, usize, Vec<u8>)> {
        let mut ii: ICONINFO = std::mem::zeroed();
        if GetIconInfo(hicon, &mut ii) == 0 {
            return None;
        }
        let result = (|| {
            if ii.hbmColor.is_null() {
                return None;
            }
            let mut bm: BITMAP = std::mem::zeroed();
            if GetObjectW(ii.hbmColor, std::mem::size_of::<BITMAP>() as i32, &mut bm as *mut _ as *mut c_void) == 0 {
                return None;
            }
            let (w, h) = (bm.bmWidth, bm.bmHeight);
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            let color = bitmap_bits(dc, ii.hbmColor, w, h);
            let mask = if ii.hbmMask.is_null() { None } else { bitmap_bits(dc, ii.hbmMask, w, h) };
            DeleteDC(dc);
            let mut px = color?;
            let has_alpha = px.chunks_exact(4).any(|p| p[3] != 0);
            for (i, p) in px.chunks_exact_mut(4).enumerate() {
                p.swap(0, 2); // BGRA -> RGBA
                if !has_alpha {
                    // ícone antigo sem canal alfa: usa a máscara (branco = transparente)
                    let transparent = mask.as_ref().map(|m| m[i * 4] != 0).unwrap_or(false);
                    p[3] = if transparent { 0 } else { 255 };
                }
            }
            Some((w as usize, h as usize, px))
        })();
        if !ii.hbmColor.is_null() {
            DeleteObject(ii.hbmColor);
        }
        if !ii.hbmMask.is_null() {
            DeleteObject(ii.hbmMask);
        }
        result
    }
}

#[cfg(windows)]
pub use shell::{icon_rgba, type_name};

#[cfg(not(windows))]
pub fn type_name(_: &Path) -> Option<String> {
    None
}
#[cfg(not(windows))]
pub fn icon_rgba(_: &Path) -> Option<(usize, usize, Vec<u8>)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thousands_separator() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1000), "1.000");
        assert_eq!(thousands(4727242752), "4.727.242.752");
    }

    #[test]
    fn error_text_without_os_code() {
        let e = std::io::Error::from_raw_os_error(5);
        let t = io_error_text(&e);
        assert!(!t.contains("os error"), "{t}");
        assert!(!t.ends_with('.'), "{t}");
    }

    #[test]
    fn details_and_icon_of_exe() {
        let exe = std::env::current_exe().unwrap();
        let d = read_details(&exe);
        assert!(d.error.is_none());
        assert!(d.size > 0);
        assert_eq!(d.extension, ".exe");
        #[cfg(windows)]
        {
            let (w, h, px) = icon_rgba(&exe).expect("ícone");
            assert!(w >= 16 && h >= 16);
            assert_eq!(px.len(), w * h * 4);
            assert!(px.chunks_exact(4).any(|p| p[3] > 0), "ícone totalmente transparente");
        }
    }
}
