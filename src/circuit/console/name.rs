//! コンソール名の規則（空でない・回路の中で一意）。

use std::collections::HashSet;

use crate::base::CircuitError;

/// コンソール名（空でない文字列）。GUI がコンソールを指す識別子。
///
/// 文字の種類は制限せず、そのままの文字列で比較する（大文字・小文字を区別し、空白の除去・正規化はしない）。
/// 回路の中での一意性は `check_console_names` が検証する。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ConsoleName(String);

impl ConsoleName {
    /// 空なら `InvalidConsoleName(name)`。
    pub fn new(name: String) -> Result<Self, CircuitError> {
        if name.is_empty() {
            return Err(CircuitError::InvalidConsoleName(name));
        }
        Ok(Self(name))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// コンソール名が重複しないことを検証する。順に見て、最初に重複した名前（2 つ目）で `DuplicateConsoleName`。
///
/// コンソールの数は信頼できない JSON から来るので、二重ループにせず 1 回の走査で調べる。
pub fn check_console_names<'a>(
    names: impl IntoIterator<Item = &'a ConsoleName>,
) -> Result<(), CircuitError> {
    let mut seen: HashSet<&str> = HashSet::new();
    for name in names {
        if !seen.insert(name.as_str()) {
            return Err(CircuitError::DuplicateConsoleName(
                name.as_str().to_string(),
            ));
        }
    }
    Ok(())
}
