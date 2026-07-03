import { useState, useEffect, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import Sidebar from "./components/Sidebar";
import CaptureView from "./components/CaptureView";
import AudioPanel from "./components/AudioPanel";
import StatusBar from "./components/StatusBar";
import SetupWizard from "./components/SetupWizard";
import DeviceDetailPanel from "./components/DeviceDetailPanel";

export interface UsbAudioDevice {
  bus_number: number;
  device_address: number;
  vid: number;
  pid: number;
  manufacturer: string | null;
  product: string | null;
  serial_number: string | null;
  usb_spec_version: string | null;
  device_class: number;
  audio_class_version: string | null;
  input_terminal_types: string[];
  output_terminal_types: string[];
  supported_formats: AudioFormat[];
  is_connected: boolean;
  is_streaming: boolean;
  current_sample_rate: number | null;
}

export interface AudioFormat {
  format_type: string;
  sample_rates: number[];
  bit_depths: number[];
  channel_count: number;
  sub_slot_size: number;
}

export interface DependencyStatus {
  usbpcap_installed: boolean;
  npcap_installed: boolean;
  interfaces: string[];
}

export default function App() {
  const [devices, setDevices] = useState<UsbAudioDevice[]>([]);
  const [selectedIdx, setSelectedIdx] = useState<number | null>(null);
  const [deps, setDeps] = useState<DependencyStatus>({
    usbpcap_installed: false,
    npcap_installed: false,
    interfaces: [],
  });
  const [showSetup, setShowSetup] = useState(false);
  const [showDetail, setShowDetail] = useState(false);
  const [isCapturing, setIsCapturing] = useState(false);
  const [packetCount, setPacketCount] = useState(0);
  const [byteCount, setByteCount] = useState(0);

  const refreshDevices = useCallback(async () => {
    try {
      const list = await invoke<UsbAudioDevice[]>("enumerate_devices");
      setDevices(list);
    } catch (e) {
      console.error("Device enum failed:", e);
    }
  }, []);

  const refreshDeps = useCallback(async () => {
    try {
      const status = await invoke<DependencyStatus>("check_dependencies");
      setDeps(status);
      if (!status.usbpcap_installed || !status.npcap_installed) {
        setShowSetup(true);
      }
    } catch (e) {
      console.error("Dep check failed:", e);
    }
  }, []);

  useEffect(() => {
    refreshDeps();
    refreshDevices();
    const interval = setInterval(refreshDevices, 3000);
    return () => clearInterval(interval);
  }, [refreshDeps, refreshDevices]);

  const selected = selectedIdx !== null ? devices[selectedIdx] : null;

  return (
    <div className="h-full flex flex-col bg-gray-950 text-gray-100 select-none">
      {showSetup && (
        <SetupWizard deps={deps} onClose={() => setShowSetup(false)} onRefresh={refreshDeps} />
      )}
      {showDetail && (
        <DeviceDetailPanel device={selected} onClose={() => setShowDetail(false)} />
      )}

      <div className="flex-1 flex overflow-hidden">
        <Sidebar
          devices={devices}
          selectedIdx={selectedIdx}
          onSelect={setSelectedIdx}
          deps={deps}
          isCapturing={isCapturing}
          onStartCapture={() => setIsCapturing(true)}
          onStopCapture={() => setIsCapturing(false)}
          onOpenSetup={() => setShowSetup(true)}
          onShowDetail={() => setShowDetail(true)}
        />
        <CaptureView isCapturing={isCapturing} packetCount={packetCount} byteCount={byteCount} />
        <AudioPanel selectedDevice={selected} isCapturing={isCapturing} packetCount={packetCount} />
      </div>

      <StatusBar
        isCapturing={isCapturing}
        packetCount={packetCount}
        byteCount={byteCount}
        deviceCount={devices.length}
        deps={deps}
        onOpenSetup={() => setShowSetup(true)}
      />
    </div>
  );
}
