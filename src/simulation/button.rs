//! ボタン（インタラクティブ入力）の実行時の状態。

use std::collections::HashMap;

use crate::circuit::flat::{CellAddr, FlatCircuit, InstanceId};
use crate::circuit::{ButtonKind, DEFAULT_BUTTON_VALUE, Input, Pos};

/// ボタンの実行時の状態。対象の展開セルを構築時に解決しておき、tick の開始時に現在の値を書き込む。
///
/// ルートのボタンと、定義の中のボタンをインスタンスごとに実体化したものを、同じ表で持つ。
/// キーは展開セルの添字（`FlatCircuit::index_of(CellAddr)`）。
#[derive(Debug, Clone)]
pub struct ButtonInputs {
    /// 実体化したボタン（ルートのボタン（`inputs` の順）、続いて各インスタンスのボタン（パス, 座標の順））。不変。
    slots: Vec<ButtonSlot>,
    /// ボタンごとの現在の値（`slots` と同じ順）。次の tick の開始時に書き込まれる。
    values: Vec<bool>,
    /// 展開セル → `slots` の添字。外部 API 用で、ホットパスでは使わない。
    by_cell: HashMap<usize, usize>,
}

/// 実体化したボタン 1 つ。
#[derive(Debug, Clone)]
struct ButtonSlot {
    kind: ButtonKind,
    /// 対象の展開セル。
    cell: usize,
    /// インスタンスパス（ルートは空文字列）。
    instance: String,
    /// インスタンスの定義のローカル座標。
    target: Pos,
}

/// 外部 API 向けのボタンの状態。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonState<'a> {
    pub kind: ButtonKind,
    /// インスタンスパス（ルートは空文字列）。
    pub instance: &'a str,
    /// インスタンスの定義のローカル座標。
    pub target: Pos,
    /// 現在の値（次の tick で書き込まれる値）。
    pub value: bool,
}

impl ButtonInputs {
    /// ルートのボタン（`inputs` のうちボタン）と、`flat` の各インスタンスの定義のボタンを実体化し、
    /// 既定値で初期化する。target の存在とインスタンスの名前は回路の構築時に検証済みであること。
    pub fn new(inputs: &[Input], flat: &FlatCircuit) -> Self {
        let mut slots: Vec<ButtonSlot> = inputs
            .iter()
            .filter_map(|input| match input {
                Input::Button(button) => Some(ButtonSlot {
                    kind: button.kind(),
                    cell: flat
                        .root_index(button.target())
                        .expect("button target must be a root cell"),
                    instance: String::new(),
                    target: button.target(),
                }),
                Input::Generator(_) | Input::Random(_) | Input::Clock(_) => None,
            })
            .collect();
        let root_count = slots.len();

        for (id, info) in flat.instances().iter().enumerate() {
            let Some(def) = &info.def else { continue };
            if def.buttons().is_empty() {
                continue;
            }
            let instance = InstanceId::new(id as u32);
            let path = flat
                .path_of(instance)
                .expect("instance with UI components must be named");
            for button in def.buttons() {
                slots.push(ButtonSlot {
                    kind: button.kind(),
                    cell: flat
                        .index_of(CellAddr::new(instance, button.target()))
                        .expect("button target must be a cell of the definition"),
                    instance: path.clone(),
                    target: button.target(),
                });
            }
        }

        // インスタンスのボタンは（パス, 座標）の順にする。インスタンス表の順（flatten の処理順）は
        // 展開の実装で変わりうるので、外部に見せる順序には使わない
        slots[root_count..].sort_by(|a, b| (&a.instance, a.target).cmp(&(&b.instance, b.target)));

        let by_cell = slots.iter().enumerate().map(|(i, s)| (s.cell, i)).collect();
        Self {
            values: vec![DEFAULT_BUTTON_VALUE; slots.len()],
            slots,
            by_cell,
        }
    }

    /// 現在の値を対象セルに書き込み、pulse ボタンの値を false に戻す。
    pub fn apply(&mut self, cell_values: &mut [bool]) {
        for (slot, value) in self.slots.iter().zip(&mut self.values) {
            cell_values[slot.cell] = *value;
            // pulse は書き込んだ tick だけ true にする（再び押されない限り、次の tick では false）
            if slot.kind == ButtonKind::Pulse {
                *value = false;
            }
        }
    }

    /// 展開セル `cell` のボタンの値を設定する。ボタンがなければ false を返す。
    pub fn set(&mut self, cell: usize, value: bool) -> bool {
        match self.by_cell.get(&cell) {
            Some(&i) => {
                self.values[i] = value;
                true
            }
            None => false,
        }
    }

    /// 展開セル `cell` のボタンの状態。ボタンがなければ None。
    pub fn get(&self, cell: usize) -> Option<ButtonState<'_>> {
        self.by_cell.get(&cell).map(|&i| self.state(i))
    }

    /// ボタンの一覧（ルートのボタン、続いて各インスタンスのボタンを（パス, 座標）の順）。
    pub fn iter(&self) -> impl Iterator<Item = ButtonState<'_>> {
        (0..self.slots.len()).map(|i| self.state(i))
    }

    /// `slots` の `i` 番目のボタンの状態。
    fn state(&self, i: usize) -> ButtonState<'_> {
        let slot = &self.slots[i];
        ButtonState {
            kind: slot.kind,
            instance: &slot.instance,
            target: slot.target,
            value: self.values[i],
        }
    }
}
