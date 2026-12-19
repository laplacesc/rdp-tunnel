use ironrdp_core::impl_as_any;
use ironrdp_pdu::PduResult;
use ironrdp_pdu::gcc::ChannelName;
use ironrdp_svc::{CompressionCondition, SvcClientProcessor, SvcMessage, SvcProcessor};
use proto::SVC_CHANNEL_NAME;
use tokio::sync::mpsc;

/// Static Virtual Channel (`rdptun`) processor bridging IronRDP's `ActiveStage`
/// to the async `TunnelEngine`.
#[derive(Debug)]
pub struct RdpTunSvc {
    inbound_tx: mpsc::UnboundedSender<Vec<u8>>,
    channel_name: ChannelName,
}

impl RdpTunSvc {
    pub fn new(inbound_tx: mpsc::UnboundedSender<Vec<u8>>) -> Self {
        let channel_name =
            ChannelName::from_utf8(SVC_CHANNEL_NAME).expect("rdptun is valid 6-byte SVC name");
        Self {
            inbound_tx,
            channel_name,
        }
    }

    pub fn channel_name_static() -> ChannelName {
        ChannelName::from_utf8(SVC_CHANNEL_NAME).expect("rdptun is valid 6-byte SVC name")
    }
}

impl_as_any!(RdpTunSvc);

impl SvcProcessor for RdpTunSvc {
    fn channel_name(&self) -> ChannelName {
        self.channel_name.clone()
    }

    fn compression_condition(&self) -> CompressionCondition {
        CompressionCondition::Never
    }

    fn max_message_size(&self) -> Option<usize> {
        Some(proto::MAX_PAYLOAD_LEN + proto::HEADER_LEN + 1024)
    }

    fn process(&mut self, payload: &[u8]) -> PduResult<Vec<SvcMessage>> {
        if !payload.is_empty() {
            let _ = self.inbound_tx.send(payload.to_vec());
        }
        Ok(Vec::new())
    }
}

impl SvcClientProcessor for RdpTunSvc {}
