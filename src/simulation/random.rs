//! rand_in（ランダム入力）の実行時の表。

use crate::circuit::flat::{CellAddr, FlatCircuit, InstanceId};
use crate::circuit::{Input, Pos};
use crate::simulation::random_bits::{DEFAULT_RANDOM_SEED, random_bit, stream_id, stream_key};

/// rand_in の実行時の表。対象の展開セルと系列の鍵を構築時に解決しておき、tick の開始時に値を書き込む。
///
/// ルートの rand_in と、定義の中の rand_in をインスタンスごとに実体化したものを、同じ表で持つ。
/// 値は（シード, インスタンスパス, ローカル座標, tick）だけで決まる（`random_bits`）。
#[derive(Debug, Clone)]
pub struct RandomInputs {
    /// 実体化した rand_in（順序は値に影響しない）。不変。
    slots: Vec<RandomSlot>,
    /// slots と同じ順の鍵（`stream_key(seed, slot.stream)`）。シードの変更で作り直す。
    keys: Vec<u64>,
    seed: u64,
}

/// 実体化した rand_in 1 つ。
#[derive(Debug, Clone)]
struct RandomSlot {
    /// 対象の展開セル。
    cell: usize,
    /// `stream_id(インスタンスパス, ローカル座標)`。
    stream: u64,
}

impl RandomInputs {
    /// ルートの rand_in（`inputs` のうち `Input::Random`）と、`flat` の各インスタンスの定義の rand_in を実体化する。
    /// シードは `DEFAULT_RANDOM_SEED`。target の存在とインスタンスの名前は回路の構築時に検証済みであること。
    pub fn new(inputs: &[Input], flat: &FlatCircuit) -> Self {
        let mut slots: Vec<RandomSlot> = inputs
            .iter()
            .filter_map(|input| match input {
                Input::Random(random) => Some(Self::slot(
                    flat.root_index(random.target())
                        .expect("rand_in target must be a root cell"),
                    "",
                    random.target(),
                )),
                Input::Generator(_) | Input::Button(_) | Input::Clock(_) => None,
            })
            .collect();

        for (id, info) in flat.instances().iter().enumerate() {
            let Some(def) = &info.def else { continue };
            if def.random_inputs().is_empty() {
                continue;
            }
            let instance = InstanceId::new(id as u32);
            let path = flat
                .path_of(instance)
                .expect("instance with UI components must be named");
            for random in def.random_inputs() {
                let cell = flat
                    .index_of(CellAddr::new(instance, random.target()))
                    .expect("rand_in target must be a cell of the definition");
                slots.push(Self::slot(cell, &path, random.target()));
            }
        }

        let mut random = Self {
            slots,
            keys: Vec::new(),
            seed: DEFAULT_RANDOM_SEED,
        };
        random.set_seed(DEFAULT_RANDOM_SEED);
        random
    }

    fn slot(cell: usize, instance: &str, target: Pos) -> RandomSlot {
        RandomSlot {
            cell,
            stream: stream_id(instance, target),
        }
    }

    /// tick `tick` の値を対象セルに書き込む。
    pub fn apply(&self, cell_values: &mut [bool], tick: u64) {
        for (slot, &key) in self.slots.iter().zip(&self.keys) {
            cell_values[slot.cell] = random_bit(key, tick);
        }
    }

    /// 現在のシード。
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// シードを変え、鍵を作り直す。
    pub fn set_seed(&mut self, seed: u64) {
        self.seed = seed;
        self.keys = self
            .slots
            .iter()
            .map(|slot| stream_key(seed, slot.stream))
            .collect();
    }
}
