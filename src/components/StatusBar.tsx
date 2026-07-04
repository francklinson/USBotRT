import { DependencyStatus } from "../App";

interface Props {
  isCapturing: boolean;
  packetCount: number;
  byteCount: number;
  deviceCount: number;
  deps: DependencyStatus;
  isAdmin: boolean;
  onOpenSetup: () => void;
}

export default function StatusBar({
  isCapturing,
  packetCount,
  byteCount,
  deviceCount,
  deps,
  isAdmin,
  onOpenSetup,
}: Props) {
  const dataStr =
    byteCount > 1024 * 1024
      ? `${(byteCount / (1024 * 1024)).toFixed(1)} MB`
      : byteCount > 1024
        ? `${(byteCount / 1024).toFixed(1)} KB`
        : `${byteCount} B`;

  return (
    <footer className="h-8 bg-gray-900 border-t border-gray-800 flex items-center px-4 gap-3 text-xs text-gray-500 shrink-0">
      <span className={isCapturing ? "text-red-400" : "text-gray-600"}>
        {isCapturing ? "● 采集中" : "○ 空闲"}
      </span>

      <span className="text-gray-700">│</span>
      <span>数据包: <span className="text-gray-300 font-mono">{packetCount.toLocaleString()}</span></span>
      <span>数据量: <span className="text-gray-300 font-mono">{dataStr}</span></span>

      <span className="text-gray-700">│</span>

      <span className={deps.npcap_installed ? "text-green-500" : "text-red-500"}>
        Npcap: {deps.npcap_installed ? "✓" : "✗"}
      </span>
      <span className={deps.usbpcap_installed ? "text-green-500" : "text-red-500"}>
        USBPcap: {deps.usbpcap_installed ? "✓" : "✗"}
      </span>

      {(!deps.npcap_installed || !deps.usbpcap_installed) && (
        <button onClick={onOpenSetup} className="text-amber-400 hover:text-amber-300 underline">
          设置
        </button>
      )}

      <div className="ml-auto flex items-center gap-3">
        {!isAdmin && (
          <span className="text-red-400 font-medium">⚠ 非管理员模式</span>
        )}
        <span>设备: {deviceCount}</span>
        <span className="text-gray-700">│</span>
        <span>v0.1.0</span>
      </div>
    </footer>
  );
}
