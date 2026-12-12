use crate::parser::json::parse_circuit_json;
use crate::simulation::report::{output_json_to_string, simulate_to_output_json};

#[test]
fn output_json_has_expected_shape() {
    let input = r#"
    {
      "wires": [
        { "src": [0, 0], "dst": [1, 0], "kind": "negative" }
      ]
    }
    "#;

    let circuit = parse_circuit_json(input).expect("json must parse");
    let output = simulate_to_output_json(circuit, 2);
    let text = output_json_to_string(&output).expect("serialization must succeed");

    assert!(text.contains("\"ticks\""));
    assert!(text.contains("\"tick\": 0"));
    assert!(text.contains("\"0,0\": 0"));
    assert!(text.contains("\"1,0\": 1"));
}
