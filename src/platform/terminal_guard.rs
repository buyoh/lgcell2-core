use crate::platform::console::Console;

/// alternate screen + raw モードの区間を表すガード。
///
/// `enter` で移行し、`leave` で明示的に復元する。`leave` を呼ばずに破棄されたとき
/// （panic の unwind や早期 return）は Drop で復元する。Drop ではエラーを無視し、
/// 標準エラーにも何も書かない（panic 中の二重 panic を避けるため）。
pub struct TerminalGuard<C: Console> {
    console: C,
    active: bool,
}

impl<C: Console> TerminalGuard<C> {
    /// 端末を alternate screen + raw モードに移行し、ガードを返す。
    pub fn enter(mut console: C) -> Result<Self, String> {
        console.enter_alternate_screen()?;
        Ok(Self {
            console,
            active: true,
        })
    }

    pub fn console_mut(&mut self) -> &mut C {
        &mut self.console
    }

    /// 端末を復元する。復元のエラーを返す。
    pub fn leave(mut self) -> Result<(), String> {
        self.active = false;
        self.console.leave_alternate_screen()
    }
}

impl<C: Console> Drop for TerminalGuard<C> {
    fn drop(&mut self) {
        if self.active {
            self.active = false;
            let _ = self.console.leave_alternate_screen();
        }
    }
}
