import { useState, useEffect, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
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
  interface_error?: string;
}

export interface PacketSummary {
  no: number;
  time: string;
  endpoint: number;
  direction: string;
  function: string;
  length: number;
  info: string;
}

interface CaptureStatsEvent {
  packets: number;
  bytes: number;
  audio_samples: number[];
  recent_packets: PacketSummary[];
}

export default function App() {
  const [devices, setDevices] = useState<UsbAudioDevice[]>([]);
  const [selectedIdx, setSelectedIdx] = useState<number | null>(null);
  const [deps, setDeps] = useState<DependencyStatus>({
    usbpcap_installed: false,
    npcap_installed: false,
    interfaces: [],
    interface_error: undefined,
  });
  const [showSetup, setShowSetup] = useState(false);
  const [showDetail, setShowDetail] = useState(false);
  const [isAdmin, setIsAdmin] = useState(true);
  const [isCapturing, setIsCapturing] = useState(false);
  const [packetCount, setPacketCount] = useState(0);
  const [byteCount, setByteCount] = useState(0);
  const [audioSamples, setAudioSamples] = useState<number[]>([]);
  const [recentPackets, setRecentPackets] = useState<PacketSummary[]>([]);

  // ── Device polling ──────────────────────────────────────────────
  const refreshDevices = useCallback(async () => {
    try {
      const list = await invoke<UsbAudioDevice[]>("enumerate_devices");
      setDevices(list);
    } catch (e) {
      console.error("设备枚举失败:", e);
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
      console.error("依赖检测失败:", e);
    }
  }, []);

  // ── Tauri event listener for real-time capture stats ─────────────
  useEffect(() => {
    let unlisten: UnlistenFn | null = null;
    const setup = async () => {
      unlisten = await listen<CaptureStatsEvent>("capture-stats", (event) => {
        setPacketCount((prev) => prev + event.payload.packets);
        setByteCount((prev) => prev + event.payload.bytes);
        if (event.payload.audio_samples.length > 0) {
          setAudioSamples(event.payload.audio_samples);
        }
        if (event.payload.recent_packets.length > 0) {
          setRecentPackets(event.payload.recent_packets);
        }
      });
    };
    setup();
    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  // ── Startup ─────────────────────────────────────────────────────
  useEffect(() => {
    refreshDeps();
    refreshDevices();
    invoke<boolean>("check_admin").then(setIsAdmin).catch(() => setIsAdmin(false));
    const interval = setInterval(refreshDevices, 3000);
    return () => clearInterval(interval);
  }, [refreshDeps, refreshDevices]);

  const selected = selectedIdx !== null ? devices[selectedIdx] : null;

  // ── Capture actions ─────────────────────────────────────────────
  const startCapture = async () => {
    if (!selected) return;
    if (!isAdmin) {
      alert("需要管理员权限才能访问 USBPcap 驱动。\n\n请右键点击 exe → 以管理员身份运行。");
      return;
    }
    try {
      await invoke("start_capture", {
        busNumber: selected.bus_number,
        deviceAddress: selected.device_address,
        endpoint: null,
      });
      setIsCapturing(true);
      setPacketCount(0);
      setByteCount(0);
    } catch (e) {
      console.error("启动抓包失败:", e);
      alert(`启动抓包失败: ${e}`);
    }
  };

  const stopCapture = async () => {
    try {
      await invoke("stop_capture");
    } catch (e) {
      console.error("停止抓包失败:", e);
    }
    setIsCapturing(false);
  };

  const exportAudio = async () => {
    if (!selected) return;
    const fmt = selected.supported_formats?.[0];
    const sampleRate = fmt?.sample_rates?.[0] || 48000;
    const channels = fmt?.channel_count || 2;
    const bitDepth = fmt?.bit_depths?.[0] || 16;
    const deviceName = selected.product || "unknown_device";
    // Get user-selected save path via Tauri dialog
    try {
      const { save } = await import("@tauri-apps/plugin-dialog");
      const filePath = await save({
        defaultPath: `${deviceName}_${new Date().toISOString().slice(0, 10)}.wav`,
        filters: [{ name: "WAV Audio", extensions: ["wav"] }],
      });
      if (!filePath) return; // user cancelled

      const result = await invoke<string>("export_audio", {
        deviceName,
        outputPath: filePath,
        sampleRate,
        channels,
        bitsPerSample: bitDepth,
      });
      alert(`音频已导出到:\n${result}`);
    } catch (e) {
      console.error("导出音频失败:", e);
      alert(`导出音频失败: ${e}`);
    }
  };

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
          onStartCapture={startCapture}
          onStopCapture={stopCapture}
          onOpenSetup={() => setShowSetup(true)}
          onShowDetail={() => setShowDetail(true)}
        />
        <CaptureView
          isCapturing={isCapturing}
          packetCount={packetCount}
          byteCount={byteCount}
          recentPackets={recentPackets}
        />
        <AudioPanel selectedDevice={selected} isCapturing={isCapturing} packetCount={packetCount} audioSamples={audioSamples} onExport={exportAudio} />
      </div>

      <StatusBar
        isCapturing={isCapturing}
        packetCount={packetCount}
        byteCount={byteCount}
        deviceCount={devices.length}
        deps={deps}
        isAdmin={isAdmin}
        onOpenSetup={() => setShowSetup(true)}
      />
    </div>
  );
}
