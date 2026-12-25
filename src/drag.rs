//! Sürükle-bırak: adaya bırakma ve raftan dışarı sürükleme.

use crate::services::clips::dropped;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows::Win32::Foundation::{DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, HWND, POINTL, S_OK};
use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, IDataObject, TYMED_HGLOBAL};
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::core::{BOOL, HRESULT, HSTRING, Ref, Result, implement};

/// Sürüklenen dosyalar adanın üstünde mi, bırakıldı mı?
pub enum Over {
    Enter,
    Leave,
    Drop(Vec<String>),
}

#[implement(IDropTarget)]
struct Target {
    tell: fn(Over),
    ok: AtomicBool,
}

fn format() -> FORMATETC {
    FORMATETC {
        cfFormat: CF_HDROP.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

impl Target_Impl {
    /// Dosyaya dokunulmaz: kaynağa "bağlantı" denir, yoksa taşıma sanıp silebilir.
    fn answer(&self, effect: *mut DROPEFFECT) {
        unsafe {
            let may = *effect;
            *effect = match self.ok.load(Relaxed) {
                true if may.contains(DROPEFFECT_LINK) => DROPEFFECT_LINK,
                true if may.contains(DROPEFFECT_COPY) => DROPEFFECT_COPY,
                _ => DROPEFFECT_NONE,
            };
        }
    }
}

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, data: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        self.ok.store(data.as_ref().is_some_and(|d| unsafe { d.QueryGetData(&format()) } == S_OK), Relaxed);
        if self.ok.load(Relaxed) {
            (self.tell)(Over::Enter);
        }
        self.answer(effect);
        Ok(())
    }

    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        self.answer(effect);
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        if self.ok.load(Relaxed) {
            (self.tell)(Over::Leave);
        }
        Ok(())
    }

    fn Drop(&self, data: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        self.answer(effect);
        if let Some(d) = data.as_ref().filter(|_| self.ok.load(Relaxed)) {
            unsafe {
                let mut m = d.GetData(&format())?;
                let files = dropped(HDROP(m.u.hGlobal.0));
                ReleaseStgMedium(&mut m);
                (self.tell)(Over::Drop(files));
            }
        }
        Ok(())
    }
}

pub fn accept(hwnd: HWND, tell: fn(Over)) -> Result<()> {
    unsafe {
        OleInitialize(None)?;
        let target: IDropTarget = Target { tell, ok: AtomicBool::new(false) }.into();
        RegisterDragDrop(hwnd, &target)
    }
}

#[implement(IDropSource)]
struct Source;

impl IDropSource_Impl for Source_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        if escape.as_bool() {
            DRAGDROP_S_CANCEL
        } else if !keys.contains(MK_LBUTTON) {
            DRAGDROP_S_DROP
        } else {
            S_OK
        }
    }

    fn GiveFeedback(&self, _: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

/// Dosyaları dışarı sürükler; bırakılana kadar döner. Yalnızca kopya ve
/// bağlantı önerilir: raf dosyayı yerinden etmez. `App` ödünçteyken çağrılmaz.
pub fn out(hwnd: HWND, files: &[String]) -> Result<bool> {
    unsafe {
        let mut ids: Vec<*const ITEMIDLIST> = Vec::new();
        for f in files {
            let mut id = std::ptr::null_mut();
            if SHParseDisplayName(&HSTRING::from(f), None, &mut id, 0, None).is_ok() {
                ids.push(id);
            }
        }
        if ids.is_empty() {
            return Ok(false);
        }
        let array = SHCreateShellItemArrayFromIDLists(&ids)?;
        ids.iter().for_each(|i| ILFree(Some(*i)));
        let data: IDataObject = array.BindToHandler(None, &BHID_DataObject)?;
        let source: IDropSource = Source.into();
        let done = SHDoDragDrop(Some(hwnd), &data, &source, DROPEFFECT_COPY | DROPEFFECT_LINK)?;
        Ok(done != DROPEFFECT_NONE)
    }
}
