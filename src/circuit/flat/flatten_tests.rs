use crate::circuit::Pos;
use crate::circuit::flat::{CellAddr, FlatCellKind, FlatWire, InstanceId, flatten};
use crate::parser::json::parse_circuit_json;

fn addr(instance: u32, x: i32, y: i32) -> CellAddr {
    CellAddr::new(InstanceId::new(instance), Pos::new(x, y))
}

/// docs/spec/sub-circuit.md の `double_inverter`（ルートの in=(0,0)・out=(1,0)、内部に inverter を 2 つ）。
/// 処理順・正規アドレス・同一視・ワイヤが docs-ai/task/sub-circuit-flatten/03 の表のとおりになる。
#[test]
fn double_inverter_is_flattened_as_documented() {
    let circuit = parse_circuit_json(
        r#"{
          "wires": [],
          "modules": [{ "def": "double_inverter", "in": [[0, 0]], "out": [[1, 0]] }],
          "defs": {
            "inverter": {
              "wires": [{ "src": [0, 0], "dst": [1, 0], "kind": "negative" }],
              "in": [[0, 0]], "out": [[1, 0]]
            },
            "double_inverter": {
              "wires": [], "in": [[0, 0]], "out": [[3, 0]],
              "modules": [
                { "def": "inverter", "in": [[0, 0]], "out": [[1, 0]] },
                { "def": "inverter", "in": [[1, 0]], "out": [[3, 0]] }
              ]
            }
          }
        }"#,
    )
    .expect("valid circuit");

    let flat = flatten(&circuit);

    // 処理順と正規アドレス: I1 = double_inverter (1)、I2・I3 = 内部の inverter (2, 3)
    assert_eq!(flat.addrs(), &[addr(0, 0, 0), addr(1, 1, 0), addr(0, 1, 0)]);

    // inverter の (0,0) → (1,0) が 2 本。どちらも即時
    assert!(flat.incoming(0).is_empty());
    assert_eq!(
        flat.incoming(1),
        &[FlatWire {
            src: 0,
            negative: true,
            delayed: false
        }]
    );
    assert_eq!(
        flat.incoming(2),
        &[FlatWire {
            src: 1,
            negative: true,
            delayed: false
        }]
    );
    assert_eq!(
        (0..3).map(|i| flat.kind(i)).collect::<Vec<_>>(),
        vec![
            FlatCellKind::Held,
            FlatCellKind::Computed,
            FlatCellKind::Computed
        ]
    );

    // インスタンス表は行きがけ順
    let parents: Vec<_> = flat
        .instances()
        .iter()
        .map(|i| (i.parent, i.module_index))
        .collect();
    assert_eq!(
        parents,
        vec![
            (None, 0),
            (Some(InstanceId::ROOT), 0),
            (Some(InstanceId::new(1)), 0),
            (Some(InstanceId::new(1)), 1),
        ]
    );

    // ルートのセルは cells() の順に展開セルへ対応する
    assert_eq!(flat.root_cells(), &[0, 2]);
    assert_eq!(flat.root_index(Pos::new(1, 0)), Some(2));
    assert_eq!(flat.root_index(Pos::new(9, 9)), None);
}

/// 定義内の逆方向ワイヤ（出力ポート → 内部セル）は遅延ワイヤになり、内部セルは
/// 出力列の直前に差し込まれる。展開セル数は、ルートのセル数と内部セル数の合計になる。
#[test]
fn backward_wire_in_def_is_delayed() {
    // latch: in=(0,0)・out=(3,0)。内部 (1,0)・(2,0)。(3,0) → (2,0) が遅延ワイヤ。
    // ルートでは in=(5,5)・out=(9,5) に置く。
    let circuit = parse_circuit_json(
        r#"{
          "wires": [{ "src": [0, 5], "dst": [5, 5], "kind": "positive" }],
          "components": [{ "type": "generator", "target": [0, 5], "pattern": "10" }],
          "modules": [{ "def": "latch", "in": [[5, 5]], "out": [[9, 5]] }],
          "defs": {
            "latch": {
              "wires": [
                { "src": [0, 0], "dst": [1, 0], "kind": "positive" },
                { "src": [1, 0], "dst": [3, 0], "kind": "positive" },
                { "src": [2, 0], "dst": [3, 0], "kind": "positive" },
                { "src": [3, 0], "dst": [2, 0], "kind": "positive" }
              ],
              "in": [[0, 0]], "out": [[3, 0]]
            }
          }
        }"#,
    )
    .expect("valid circuit");

    let flat = flatten(&circuit);

    // ルート 3 セル + latch の内部 2 セル
    assert_eq!(flat.len(), circuit.cells().len() + 2);
    assert_eq!(
        flat.addrs(),
        &[
            addr(0, 0, 5),
            addr(0, 5, 5),
            addr(1, 1, 0),
            addr(1, 2, 0),
            addr(0, 9, 5)
        ]
    );
    assert_eq!(flat.kind(0), FlatCellKind::External);
    // (3,0) → (2,0): ローカルで dst < src なので遅延
    assert_eq!(
        flat.incoming(3),
        &[FlatWire {
            src: 4,
            negative: false,
            delayed: true
        }]
    );
    // (1,0)・(2,0) → (3,0) は即時
    assert!(flat.incoming(4).iter().all(|w| !w.delayed));
    assert_eq!(flat.wire_count(), 5);
}

/// 等価なセルのマージ（docs-ai/task/optimization/cell-merge-optimization.md）。
/// 即時の正ワイヤだけで、同じ等価グループから入力を受けるセルが `Alias` になる。
#[test]
fn cells_driven_only_by_one_equivalence_group_become_alias() {
    // (0,0) → (1,0)・(1,1) → (2,0) は即時の正ワイヤ。(2,0) の入力元はどちらも (0,0) のグループ。
    // (0,2) は別のグループ（Held）なので、(0,0) と (0,2) から入力を受ける (3,1) は Computed。
    // (1,2) は負ワイヤ、(0,3) は遅延ワイヤ（dst < src）で入力を受けるので Computed。
    // (4,0) は Computed の (3,1) から正ワイヤで受けるので Alias（グループの代表元は (3,1)）
    let circuit = parse_circuit_json(
        r#"{
          "wires": [
            { "src": [0, 0], "dst": [1, 0], "kind": "positive" },
            { "src": [0, 0], "dst": [1, 1], "kind": "positive" },
            { "src": [1, 0], "dst": [2, 0], "kind": "positive" },
            { "src": [1, 1], "dst": [2, 0], "kind": "positive" },
            { "src": [0, 0], "dst": [3, 1], "kind": "positive" },
            { "src": [0, 2], "dst": [3, 1], "kind": "positive" },
            { "src": [0, 2], "dst": [1, 2], "kind": "negative" },
            { "src": [2, 0], "dst": [0, 3], "kind": "positive" },
            { "src": [3, 1], "dst": [4, 0], "kind": "positive" }
          ]
        }"#,
    )
    .expect("valid circuit");

    let flat = flatten(&circuit);

    let kind_of = |x, y| flat.kind(flat.root_index(Pos::new(x, y)).expect("root cell"));
    assert_eq!(kind_of(0, 0), FlatCellKind::Held);
    assert_eq!(kind_of(0, 2), FlatCellKind::Held);
    assert_eq!(kind_of(1, 0), FlatCellKind::Alias);
    assert_eq!(kind_of(1, 1), FlatCellKind::Alias);
    assert_eq!(kind_of(2, 0), FlatCellKind::Alias);
    assert_eq!(kind_of(3, 1), FlatCellKind::Computed);
    assert_eq!(kind_of(1, 2), FlatCellKind::Computed);
    assert_eq!(kind_of(0, 3), FlatCellKind::Computed);
    assert_eq!(kind_of(4, 0), FlatCellKind::Alias);
}
