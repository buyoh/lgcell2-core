//! シナリオの実行結果を JSON Lines（1 行 1 レコード）で書き出す。形式は docs/spec/scenario.md。

use std::io::{self, ErrorKind, Write};

use serde::Serialize;

use crate::scenario::model::CellRef;
use crate::scenario::runner::{
    Header, Mismatch, MismatchSource, ScenarioSink, ScenarioSummary, StateRecord,
};
use crate::simulation::report::MismatchJson;

/// 出力形式の版。互換性のない変更をしたら増やす。
const FORMAT_VERSION: u32 = 1;

/// レコードを JSON Lines で `W` に書く出力先。
///
/// 読み手が先に終了した（broken pipe）ら、以降の書き込みを捨てて成功として扱う。検証の結果を
/// `| head` などで失わないため（実行と検証は最後まで続く）。ほかの I/O エラーはそのまま返す。
#[derive(Debug)]
pub struct JsonLinesSink<W: Write> {
    writer: W,
    closed: bool,
}

impl<W: Write> JsonLinesSink<W> {
    pub fn new(writer: W) -> Self {
        Self {
            writer,
            closed: false,
        }
    }

    /// 読み手が先に終了し、書き込みを捨てているか。
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn into_inner(self) -> W {
        self.writer
    }

    fn write_record(&mut self, record: &RecordJson<'_>) -> io::Result<()> {
        self.write_with(|writer| {
            serde_json::to_writer(&mut *writer, record)?;
            writer.write_all(b"\n")
        })
    }

    /// 閉じていなければ `write` を行う。broken pipe なら閉じる。
    fn write_with(&mut self, write: impl FnOnce(&mut W) -> io::Result<()>) -> io::Result<()> {
        if self.closed {
            return Ok(());
        }
        match write(&mut self.writer) {
            Err(e) if e.kind() == ErrorKind::BrokenPipe => {
                self.closed = true;
                Ok(())
            }
            result => result,
        }
    }
}

impl<W: Write> ScenarioSink for JsonLinesSink<W> {
    type Error = io::Error;

    fn header(&mut self, header: &Header<'_>) -> io::Result<()> {
        self.write_record(&RecordJson::Header {
            format: FORMAT_VERSION,
            ticks: header.ticks,
            seed: header.seed,
            cells: header.cells.iter().map(CellRefJson::from).collect(),
        })
    }

    fn state(&mut self, record: &StateRecord<'_>) -> io::Result<()> {
        let bits = |values: &[bool]| values.iter().map(|&v| u8::from(v)).collect();
        self.write_record(&match record {
            StateRecord::Initial { values } => RecordJson::Initial {
                values: bits(values),
            },
            StateRecord::Values { tick, values } => RecordJson::Tick {
                tick: *tick,
                values: Some(bits(values)),
                changes: None,
            },
            StateRecord::Changes { tick, changes } => RecordJson::Tick {
                tick: Some(*tick),
                values: None,
                changes: Some(changes.iter().map(|&(i, v)| (i, u8::from(v))).collect()),
            },
        })
    }

    fn mismatch(&mut self, mismatch: &Mismatch<'_>) -> io::Result<()> {
        self.write_record(&RecordJson::Mismatch {
            source: match mismatch.source {
                MismatchSource::Tester => "tester",
                MismatchSource::Expect => "expect",
            },
            mismatch: MismatchJson {
                instance: mismatch.instance,
                target: [mismatch.target.x, mismatch.target.y],
                tick: mismatch.tick,
                expected: mismatch.expected.into(),
                actual: mismatch.actual.into(),
            },
        })
    }

    fn summary(&mut self, summary: &ScenarioSummary) -> io::Result<()> {
        self.write_record(&RecordJson::Summary {
            ticks: summary.ticks,
            passed: summary.passed(),
            tester_mismatches: summary.tester_mismatches,
            expect_mismatches: summary.expect_mismatches,
        })?;
        self.write_with(|writer| writer.flush())
    }
}

/// 出力の 1 行（`type` で区別する）。値は 0 / 1。
#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum RecordJson<'a> {
    Header {
        format: u32,
        ticks: u64,
        seed: u64,
        cells: Vec<CellRefJson<'a>>,
    },
    Initial {
        values: Vec<u8>,
    },
    Tick {
        tick: Option<u64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        values: Option<Vec<u8>>,
        #[serde(skip_serializing_if = "Option::is_none")]
        changes: Option<Vec<(usize, u8)>>,
    },
    Mismatch {
        source: &'static str,
        #[serde(flatten)]
        mismatch: MismatchJson<'a>,
    },
    Summary {
        ticks: u64,
        passed: bool,
        tester_mismatches: u64,
        expect_mismatches: u64,
    },
}

/// セルの参照。
#[derive(Serialize)]
struct CellRefJson<'a> {
    instance: &'a str,
    target: [i32; 2],
}

impl<'a> From<&'a CellRef> for CellRefJson<'a> {
    fn from(cell: &'a CellRef) -> Self {
        Self {
            instance: &cell.instance,
            target: [cell.target.x, cell.target.y],
        }
    }
}
