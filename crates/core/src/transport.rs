use serde::Serialize;
#[derive(Clone, Debug, Serialize)]
pub struct DeviceCapabilities {
    pub vendor_id: u16,
    pub product_id: u16,
    pub protocol_verified: bool,
    pub layout_verified: bool,
    pub volatile_per_key_verified: bool,
    pub physical_output_enabled: bool,
    pub reason: String,
}
impl Default for DeviceCapabilities {
    fn default() -> Self {
        Self { vendor_id:0x258a,product_id:0x0049,protocol_verified:true,layout_verified:false,volatile_per_key_verified:true,physical_output_enabled:false,reason:"Flujo RGB de música confirmado en la unidad 0103. Cinco referencias LED verificadas; geometry/LED map documented by the project. Conexión manual, original cerrado, hasta 15 Hz medidos y brillo configurable.".into() }
    }
}
/// Unverified/fallback transports cannot write. The host contains a separate,
/// device-specific music transport with a fixed packet and descriptor checks.
pub struct LightingTransport;
impl LightingTransport {
    pub fn write_frame(&self, _frame: &[[u8; 3]]) -> anyhow::Result<()> {
        anyhow::bail!("Salida física bloqueada: protocolo no verificado")
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn no_frame_can_bypass_gate() {
        let t = super::LightingTransport;
        for n in [0, 1, 94, 95, 1024] {
            assert!(t.write_frame(&vec![[255; 3]; n]).is_err());
        }
        assert!(!super::DeviceCapabilities::default().physical_output_enabled);
    }
}
