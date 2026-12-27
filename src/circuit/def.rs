use std::collections::HashSet;

use crate::base::CircuitError;
use crate::circuit::component_check::{check_display_footprints, check_input_targets};
use crate::circuit::{
    Button, CellColor3Light, CellLight, CircuitBody, Clock, ExpandedSize, ExpansionLimits,
    PortColumn, Pos, RandomInput,
};

/// 定義の中の UI コンポーネント（定義のローカル座標）。インスタンスごとに実体化する。
#[derive(Debug, Default)]
pub struct DefComponents {
    pub buttons: Vec<Button>,
    pub random_inputs: Vec<RandomInput>,
    pub clocks: Vec<Clock>,
    pub lights: Vec<CellLight>,
    pub color_lights: Vec<CellColor3Light>,
}

impl DefComponents {
    /// 本体のセルである必要があるマス（ボタン・rand_in・clock・cell_light の target、cell_color3_light の 3 端子。
    /// cell_color3_light の右下は含まない）。パーサはこれを本体のセルに加え、`with_components` は検証する。
    pub fn cells(&self) -> impl Iterator<Item = Pos> + '_ {
        self.input_targets()
            .chain(self.lights.iter().map(CellLight::target))
            .chain(
                self.color_lights
                    .iter()
                    .flat_map(CellColor3Light::terminals),
            )
    }

    /// 外部駆動セルになる target（ボタン・rand_in・clock）。
    pub fn input_targets(&self) -> impl Iterator<Item = Pos> + '_ {
        self.buttons
            .iter()
            .map(Button::target)
            .chain(self.random_inputs.iter().map(RandomInput::target))
            .chain(self.clocks.iter().map(Clock::target))
    }

    /// UI コンポーネントが 1 つもないか。
    pub fn is_empty(&self) -> bool {
        self.buttons.is_empty()
            && self.random_inputs.is_empty()
            && self.clocks.is_empty()
            && self.lights.is_empty()
            && self.color_lights.is_empty()
    }
}

/// サブ回路定義（再利用できる回路テンプレート）。構築後は不変で、インスタンス間で Arc により共有する。
///
/// 構築時に、定義ポートの制約・帯制約・展開サイズの上限（`ExpansionLimits::DEFAULT`）を検証する。
///
/// UI コンポーネント（ボタン・rand_in・clock・cell_light・cell_color3_light）は `with_components` で足す。インスタンスごとに実体化され、
/// 外部からは（インスタンスパス, 定義のローカル座標）で指す（docs-ai/done-task/ui-components/sub-circuit-placement.md）。
#[derive(Debug)]
pub struct SubCircuitDef {
    /// 定義名。展開後のインスタンス表とデバッグ表示に使う（エラーの包みには使わない）。
    name: String,
    body: CircuitBody,
    /// 定義の入力ポート（定義ローカル座標）。
    input: PortColumn,
    /// 定義の出力ポート（定義ローカル座標）。
    output: PortColumn,
    /// 定義の中の UI コンポーネント（定義のローカル座標）。インスタンスごとに実体化する。
    components: DefComponents,
    /// この定義か、中のモジュールの定義（再帰的に）に UI コンポーネントがあるか。
    /// あれば、この定義のモジュールには名前が必須（`CircuitBody::new` が検証する）。
    has_ui_components: bool,
}

impl SubCircuitDef {
    /// 定義を構築する。ポート配列が空の定義も受け付ける（インスタンス化は `ModuleInstance::new` が拒否する）。
    pub fn new(
        name: String,
        body: CircuitBody,
        input: Vec<Pos>,
        output: Vec<Pos>,
    ) -> Result<Self, CircuitError> {
        let input = PortColumn::new(input)?;
        let output = PortColumn::new(output)?;

        if let (Some(in_x), Some(out_x)) = (input.x(), output.x())
            && out_x <= in_x
        {
            return Err(CircuitError::SubOutputBeforeSubInput { in_x, out_x });
        }

        for &pos in input.as_slice().iter().chain(output.as_slice()) {
            if !body.contains_cell(pos) {
                return Err(CircuitError::PortCellNotFound(pos));
            }
        }

        for &pos in input.as_slice() {
            if !body.incoming_indices(pos).is_empty() {
                return Err(CircuitError::SubInputHasIncomingWires(pos));
            }
        }

        // 中のモジュールの定義は構築済み（トポロジカル順）なので、その値を使える
        let has_ui_components = body
            .modules()
            .iter()
            .any(|module| module.def().has_ui_components());
        let def = Self {
            name,
            body,
            input,
            output,
            components: DefComponents::default(),
            has_ui_components,
        };

        // 深さの上限により、定義の入れ子の解放（Drop）と flatten の再帰が stack overflow しない。
        // 未使用の定義にも課す。
        ExpansionLimits::DEFAULT.check(&def.instantiated_size())?;

        def.check_band()?;
        Ok(def)
    }

    /// 帯制約: 定義自身のポート以外のすべてのセル c が、辞書順で
    /// 「すべての入力ポート < c < すべての出力ポート」を満たすことを検証する。
    /// 違反したセルのうち辞書順で最小のものを返す。
    ///
    /// Bug fix (spec-review 01): 階層エンジンの `evaluate_module` は親の入力値をサブ回路の
    /// `cell_values` と `prev_cell_values` の両方に書いていた。そのため、入力ポートから辞書順で
    /// 手前のセルへ向かう逆方向（遅延）ワイヤが前 tick ではなく今 tick の値を読み、
    /// インライン展開した回路と結果が変わっていた。
    /// 帯制約で入力ポートより手前（および出力ポートより後ろ）にセルを置くこと自体を禁止し、
    /// 定義のローカル座標での遅延判定と、展開後の処理順を一致させる。
    /// 対象には、定義の中に置いたモジュールのポートセルも含む（含めないと、ネストした
    /// モジュールの出力を出力ポートより後ろに置けて、同じ食い違いが起こる）。
    fn check_band(&self) -> Result<(), CircuitError> {
        // ポート列は y 昇順の列なので、最後の入力ポートが最大、最初の出力ポートが最小
        let lower = self.input.last();
        let upper = self.output.first();
        for &cell in self.body.cells() {
            if self.input.contains(cell) || self.output.contains(cell) {
                continue;
            }
            let before_input = lower.is_some_and(|lo| cell <= lo);
            let after_output = upper.is_some_and(|hi| cell >= hi);
            if before_input || after_output {
                return Err(CircuitError::SubCellOutsideBand(cell));
            }
        }
        Ok(())
    }

    /// UI コンポーネントを足す。target（cell_color3_light は 3 端子）は本体のセルであること。
    ///
    /// 検証（順に。最初の違反を返す）:
    /// 1. 全コンポーネントのセルが本体のセル（`ComponentTargetNotFound`）
    /// 2. ボタン・rand_in・clock が定義ポートにない（`ButtonOnDefPort` / `RandomInputOnDefPort` / `ClockOnDefPort`）。
    ///    入力ポートは親側のセルと、出力ポートは親のモジュールの出力ポートと同じ展開セルなので、二重に駆動される。
    ///    cell_light・cell_color3_light は値を読むだけなので、ポートにも置ける
    /// 3. ルートの `Circuit::from_parts` と同じ入力の制約（入力ワイヤ・重複・モジュールの出力ポート）
    /// 4. cell_light の target・cell_color3_light の左上の重複（`DuplicateOutputTarget`）
    /// 5. 表示コンポーネントの占有マス（`check_display_footprints`）
    ///
    /// target は本体のセルなので、`new` で済ませた帯制約・展開サイズの検証はやり直さない。
    ///
    /// 1 つの定義に 1 回だけ呼ぶ（2 回目は前回の UI コンポーネントを置き換える。重複の検証は 1 回の呼び出しの中だけ）。
    pub fn with_components(mut self, components: DefComponents) -> Result<Self, CircuitError> {
        debug_assert!(
            self.components.is_empty(),
            "with_components() must be called at most once"
        );
        let DefComponents {
            buttons,
            random_inputs,
            clocks,
            lights,
            color_lights,
        } = &components;
        // 本体は構築済みで target を加えられないので、本体の外の target を拒否する
        // （拒否しないと flatten やシミュレータの対象セルの解決で panic する）
        if let Some(cell) = components.cells().find(|&c| !self.body.contains_cell(c)) {
            return Err(CircuitError::ComponentTargetNotFound(cell));
        }
        let on_port = |target: Pos| self.input.contains(target) || self.output.contains(target);
        if let Some(button) = buttons.iter().find(|b| on_port(b.target())) {
            return Err(CircuitError::ButtonOnDefPort(button.target()));
        }
        if let Some(random) = random_inputs.iter().find(|r| on_port(r.target())) {
            return Err(CircuitError::RandomInputOnDefPort(random.target()));
        }
        if let Some(clock) = clocks.iter().find(|c| on_port(c.target())) {
            return Err(CircuitError::ClockOnDefPort(clock.target()));
        }
        check_input_targets(&self.body, components.input_targets())?;
        let mut light_targets: HashSet<Pos> = HashSet::new();
        for target in lights.iter().map(CellLight::target) {
            if !light_targets.insert(target) {
                return Err(CircuitError::DuplicateOutputTarget(target));
            }
        }
        let mut color_light_origins: HashSet<Pos> = HashSet::new();
        for origin in color_lights.iter().map(CellColor3Light::origin) {
            if !color_light_origins.insert(origin) {
                return Err(CircuitError::DuplicateOutputTarget(origin));
            }
        }
        check_display_footprints(
            &self.body,
            lights.iter().map(CellLight::target),
            color_lights,
        )?;

        self.has_ui_components |= !components.is_empty();
        self.components = components;
        Ok(self)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// 定義の中の外部駆動セルになる target（ボタン・rand_in・clock。定義のローカル座標）。
    pub fn input_targets(&self) -> impl Iterator<Item = Pos> + '_ {
        self.components.input_targets()
    }

    /// 定義の中のボタン（定義のローカル座標）。
    pub fn buttons(&self) -> &[Button] {
        &self.components.buttons
    }

    /// 定義の中の rand_in（定義のローカル座標）。
    pub fn random_inputs(&self) -> &[RandomInput] {
        &self.components.random_inputs
    }

    /// 定義の中の clock（定義のローカル座標）。
    pub fn clocks(&self) -> &[Clock] {
        &self.components.clocks
    }

    /// 定義の中の cell_light（定義のローカル座標）。
    pub fn lights(&self) -> &[CellLight] {
        &self.components.lights
    }

    /// 定義の中の cell_color3_light（定義のローカル座標）。
    pub fn color_lights(&self) -> &[CellColor3Light] {
        &self.components.color_lights
    }

    /// この定義か、中のモジュールの定義（再帰的に）に UI コンポーネントがあるか。
    pub fn has_ui_components(&self) -> bool {
        self.has_ui_components
    }

    pub fn body(&self) -> &CircuitBody {
        &self.body
    }

    /// 定義の入力ポート（定義ローカル座標）。
    pub fn input(&self) -> &PortColumn {
        &self.input
    }

    /// 定義の出力ポート（定義ローカル座標）。
    pub fn output(&self) -> &PortColumn {
        &self.output
    }

    /// 1 回インスタンス化したときに増える展開セル数。
    /// 定義ポートは親のモジュールポートと同一視されるので数えない。
    pub fn inner_cells(&self) -> u64 {
        let ports = (self.input.len() + self.output.len()) as u64;
        self.body.expanded().cells.saturating_sub(ports)
    }

    /// この定義を 1 回インスタンス化したときの規模。上限の判定に使う。
    pub fn instantiated_size(&self) -> ExpandedSize {
        let body = self.body.expanded();
        ExpandedSize {
            cells: body.cells,
            wires: body.wires,
            instances: body.instances.saturating_add(1),
            depth: body.depth.saturating_add(1),
        }
    }
}
