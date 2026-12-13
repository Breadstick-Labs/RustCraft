//! Prefer DirectX 12 on comparable hardware. On some Windows drivers the
//! Vulkan device can enumerate successfully but crash during initialization.
use eframe::egui_wgpu::{WgpuSetup, WgpuSetupCreateNew};
use std::sync::Arc;
use wgpu::{Backend, DeviceType, PowerPreference};

pub(super) fn setup() -> WgpuSetup {
    let mut setup = WgpuSetupCreateNew::default();
    if std::env::var_os("WGPU_BACKEND").is_none() {
        let power = setup.power_preference;
        setup.native_adapter_selector = Some(Arc::new(move |adapters, surface| {
            adapters
                .iter()
                .filter(|a| surface.is_none_or(|s| a.is_surface_supported(s)))
                .min_by_key(|a| {
                    let info = a.get_info();
                    rank(info.device_type, info.backend, power)
                })
                .cloned()
                .ok_or_else(|| "No graphics adapter supports the game window".to_owned())
        }));
    }
    setup.into()
}

// Honor the requested GPU class before comparing backends. In particular,
// a software DX12 driver must never displace a hardware Vulkan adapter.
fn rank(device: DeviceType, backend: Backend, power: PowerPreference) -> (u8, bool) {
    let low_power = power == PowerPreference::LowPower;
    let class = match device {
        DeviceType::DiscreteGpu => u8::from(low_power),
        DeviceType::IntegratedGpu => u8::from(!low_power),
        DeviceType::Other => 2,
        DeviceType::VirtualGpu => 3,
        DeviceType::Cpu => 4,
    };
    (class, backend != Backend::Dx12)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefer_dx12_only_within_a_gpu_class() {
        use Backend::{Dx12, Vulkan};
        use DeviceType::{Cpu, DiscreteGpu, IntegratedGpu};
        use PowerPreference::{HighPerformance, LowPower};

        for power in [HighPerformance, LowPower] {
            for gpu in [DiscreteGpu, IntegratedGpu] {
                assert!(rank(gpu, Dx12, power) < rank(gpu, Vulkan, power));
                assert!(rank(gpu, Vulkan, power) < rank(Cpu, Dx12, power));
            }
        }
        assert!(
            rank(DiscreteGpu, Vulkan, HighPerformance) < rank(IntegratedGpu, Dx12, HighPerformance)
        );
        assert!(rank(IntegratedGpu, Vulkan, LowPower) < rank(DiscreteGpu, Dx12, LowPower));
    }
}
