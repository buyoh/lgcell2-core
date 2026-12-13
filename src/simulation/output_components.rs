//! 出力コンポーネント（tester・cell_light・cell_color3_light）の一覧。GUI が描画方法を決めるためのメタデータ。

use crate::circuit::flat::{FlatCircuit, InstanceId};
use crate::circuit::{Output, OutputComponent, OutputKind, Pos};

/// 出力コンポーネントの一覧。構築時に、ルートの出力と、定義の中の表示コンポーネント（cell_light・cell_color3_light）を
/// インスタンスごとに実体化して作る。不変。
#[derive(Debug, Clone)]
pub struct OutputComponents {
    entries: Vec<OutputEntry>,
}

/// 実体化した出力コンポーネント 1 つ。
#[derive(Debug, Clone)]
struct OutputEntry {
    kind: OutputKind,
    /// インスタンスパス（ルートは空文字列）。
    instance: String,
    /// インスタンスの定義のローカル座標。
    target: Pos,
}

/// 外部 API 向けの出力コンポーネントの情報。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputComponentInfo<'a> {
    pub kind: OutputKind,
    /// インスタンスパス（ルートは空文字列）。
    pub instance: &'a str,
    /// インスタンスの定義のローカル座標。
    pub target: Pos,
}

impl OutputComponents {
    /// ルートの出力（`outputs` の順）に続けて、各インスタンスの定義の表示コンポーネントを（パス, 座標）の順に並べる。
    /// cell_color3_light の座標は左上（R 端子）。
    /// インスタンスの名前は回路の構築時に検証済みであること。
    pub fn new(outputs: &[Output], flat: &FlatCircuit) -> Self {
        let mut entries: Vec<OutputEntry> = outputs
            .iter()
            .map(|output| OutputEntry {
                kind: output.kind(),
                instance: output.instance().to_string(),
                target: output.target(),
            })
            .collect();
        let root_count = entries.len();

        for (id, info) in flat.instances().iter().enumerate() {
            let Some(def) = &info.def else { continue };
            if def.lights().is_empty() && def.color_lights().is_empty() {
                continue;
            }
            let path = flat
                .path_of(InstanceId::new(id as u32))
                .expect("instance with UI components must be named");
            entries.extend(def.lights().iter().map(|light| OutputEntry {
                kind: OutputKind::CellLight,
                instance: path.clone(),
                target: light.target(),
            }));
            entries.extend(def.color_lights().iter().map(|light| OutputEntry {
                kind: OutputKind::CellColor3Light,
                instance: path.clone(),
                target: light.origin(),
            }));
        }
        // インスタンスの表示コンポーネント（cell_light・cell_color3_light を合わせて）は（パス, 座標）の順にする
        // （ButtonInputs と同じ理由）。占有マスが重ならないので、同じ（パス, 座標）の 2 つはない
        entries[root_count..].sort_by(|a, b| (&a.instance, a.target).cmp(&(&b.instance, b.target)));
        Self { entries }
    }

    /// 出力コンポーネントの一覧。
    pub fn iter(&self) -> impl Iterator<Item = OutputComponentInfo<'_>> {
        self.entries.iter().map(|entry| OutputComponentInfo {
            kind: entry.kind,
            instance: &entry.instance,
            target: entry.target,
        })
    }
}
