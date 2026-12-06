//! A tela cheia nativa do macOS (a do botão verde), que o minifb não oferece.
//!
//! O minifb dá o ponteiro da NSWindow; daqui, mandamos mensagens a ela pela
//! runtime do Objective-C, como `[janela toggleFullScreen:nil]` faria em
//! Objective-C. No Mac com chip Apple, `objc_msgSend` precisa ser chamado com
//! o tipo exato de cada mensagem, por isso o `transmute` para cada assinatura.

use std::ffi::{CString, c_char, c_void};

#[link(name = "objc", kind = "dylib")]
unsafe extern "C" {
    fn sel_registerName(nome: *const c_char) -> *mut c_void;
    fn objc_msgSend();
}

/// NSWindowCollectionBehaviorFullScreenPrimary: a janela pode ir para tela cheia.
const PODE_TELA_CHEIA: u64 = 1 << 7;
/// NSWindowStyleMaskFullScreen: a janela está em tela cheia agora.
const EM_TELA_CHEIA: u64 = 1 << 14;

fn seletor(nome: &str) -> *mut c_void {
    let c = CString::new(nome).expect("seletor sem zero no meio");
    unsafe { sel_registerName(c.as_ptr()) }
}

/// Liga o botão verde de tela cheia na janela.
pub fn permitir_tela_cheia(nswindow: *mut c_void) {
    if nswindow.is_null() {
        return;
    }
    let mandar: extern "C" fn(*mut c_void, *mut c_void, u64) =
        unsafe { std::mem::transmute(objc_msgSend as unsafe extern "C" fn()) };
    mandar(nswindow, seletor("setCollectionBehavior:"), PODE_TELA_CHEIA);
}

/// Entra ou sai da tela cheia, com a animação do sistema.
pub fn alternar_tela_cheia(nswindow: *mut c_void) {
    if nswindow.is_null() {
        return;
    }
    let mandar: extern "C" fn(*mut c_void, *mut c_void, *mut c_void) =
        unsafe { std::mem::transmute(objc_msgSend as unsafe extern "C" fn()) };
    mandar(nswindow, seletor("toggleFullScreen:"), std::ptr::null_mut());
}

pub fn em_tela_cheia(nswindow: *mut c_void) -> bool {
    if nswindow.is_null() {
        return false;
    }
    let perguntar: extern "C" fn(*mut c_void, *mut c_void) -> u64 =
        unsafe { std::mem::transmute(objc_msgSend as unsafe extern "C" fn()) };
    perguntar(nswindow, seletor("styleMask")) & EM_TELA_CHEIA != 0
}
