use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::opcode::Opcode;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GatewayFrame {
    pub op: Opcode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub d: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub s: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t: Option<String>,
}

impl GatewayFrame {
    pub fn new(op: Opcode, payload: impl Serialize) -> Result<Self, serde_json::Error> {
        Ok(Self {
            op,
            d: Some(serde_json::to_value(payload)?),
            s: None,
            t: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::HelloPayload;

    #[test]
    fn parses_hello_frame() {
        let raw = r#"{"op":6,"d":{"heartbeatInterval":41250}}"#;
        let frame: GatewayFrame = serde_json::from_str(raw).unwrap();
        assert_eq!(frame.op, Opcode::Hello);

        let hello: HelloPayload = serde_json::from_value(frame.d.unwrap()).unwrap();
        assert_eq!(hello.heartbeat_interval, 41250);
    }
}
