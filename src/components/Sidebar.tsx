import { UsbAudioDevice, DependencyStatus } from "../App";

interface Props {
  devices: UsbAudioDevice[];
  selectedIdx: number | null;
  onSelect: (idx: number) => void;
  deps: DependencyStatus;
  isCapturing: boolean;
  onStartCapture: () => void;
  onStopCapture: () => void;
  onOpenSetup: () => void;
  onShowDetail: () => void;
}

export default function Sidebar({
  devices,
  selectedIdx,
  onSelect,
  deps,
  isCapturing,
  onStartCapture,
  onStopCapture,
  onOpenSetup,
  onShowDetail,
}: Props) {
  const selected = selectedIdx !== null ? devices[selectedIdx] : null;
  const depsReady = deps.usbpcap_installed && deps.npcap_installed;

  return (
    <aside className="w-80 bg-gray-900 border-r border-gray-800 flex flex-col shrink-0">
      <div className="p-4 border-b border-gray-800">
        <div className="flex items-center justify-between">
          <h2 className="text-sm font-semibold uppercase tracking-wider text-gray-400">
            USB 音频设备
          </h2>
          <span className="text-xs bg-gray-800 px-2 py-0.5 rounded-full text-gray-500">
            {devices.length}
          </span>
        </div>
        {!depsReady && (
          <button
            onClick={onOpenSetup}
            className="mt-2 w-full text-xs bg-amber-600/20 text-amber-400 border border-amber-600/30 rounded px-2 py-1 hover:bg-amber-600/30 transition-colors"
          >
            ⚠ 驱动未安装 — 设置
          </button>
        )}
      </div>

      <div className="flex-1 overflow-y-auto">
        {devices.length === 0 ? (
          <div className="p-6 text-center text-gray-600 text-sm">
            <div className="text-3xl mb-2">🎤</div>
            未发现 USB 音频设备
            <div className="mt-1 text-xs">请连接设备后重试</div>
          </div>
        ) : (
          devices.map((dev, idx) => (
            <button
              key={`${dev.bus_number}-${dev.device_address}`}
              onClick={() => onSelect(idx)}
              className={`w-full text-left p-3 border-b border-gray-800/50 hover:bg-gray-800/50 transition-colors ${
                selectedIdx === idx ? "bg-accent/10 border-l-2 border-l-accent" : ""
              }`}
            >
              <div className="flex items-center gap-2">
                <span
                  className={`w-2 h-2 rounded-full shrink-0 ${
                    dev.is_connected
                      ? dev.is_streaming
                        ? "bg-green-500 pulse-recording"
                        : "bg-green-600"
                      : "bg-gray-600"
                  }`}
                />
                <div className="min-w-0 flex-1">
                  <div className="text-sm font-medium truncate">
                    {dev.product || "未知设备"}
                  </div>
                  <div className="text-xs text-gray-500 truncate">
                    {dev.manufacturer || ""}
                  </div>
                </div>
                {dev.audio_class_version && (
                  <span className="text-[10px] bg-gray-800 px-1.5 py-0.5 rounded text-gray-500 shrink-0">
                    {dev.audio_class_version}
                  </span>
                )}
              </div>
              <div className="text-[10px] text-gray-600 mt-1">
                {hex(dev.vid)}:{hex(dev.pid)} | 总线 {dev.bus_number}
                {dev.supported_formats.length > 0 &&
                  ` | ${dev.supported_formats[0].channel_count}声道`}
              </div>
            </button>
          ))
        )}
      </div>

      {selected && (
        <div className="border-t border-gray-800 p-3 space-y-2">
          <div className="flex items-center justify-between">
            <h3 className="text-xs font-semibold uppercase tracking-wider text-gray-500">
              {selected.product || "设备"}
            </h3>
            <button
              onClick={onShowDetail}
              className="text-[10px] text-accent hover:text-accent-hover underline"
            >
              完整详情 →
            </button>
          </div>
          <div className="grid grid-cols-2 gap-x-3 gap-y-1 text-[11px]">
            <span className="text-gray-500">VID:PID</span>
            <span className="text-gray-300 font-mono text-right">
              {hex(selected.vid)}:{hex(selected.pid)}
            </span>
            <span className="text-gray-500">总线</span>
            <span className="text-gray-300 text-right">{selected.bus_number}</span>
            <span className="text-gray-500">地址</span>
            <span className="text-gray-300 text-right">{selected.device_address}</span>
            {selected.audio_class_version && (
              <>
                <span className="text-gray-500">协议</span>
                <span className="text-gray-300 text-right">{selected.audio_class_version}</span>
              </>
            )}
            {selected.supported_formats[0] && (
              <>
                <span className="text-gray-500">格式</span>
                <span className="text-gray-300 text-right">
                  {selected.supported_formats[0].channel_count}声道 /{" "}
                  {selected.supported_formats[0].bit_depths[0]}位
                </span>
              </>
            )}
          </div>
        </div>
      )}

      <div className="p-3 border-t border-gray-800">
        {isCapturing ? (
          <button
            onClick={onStopCapture}
            className="w-full bg-red-600 hover:bg-red-700 text-white rounded py-2 text-sm font-medium transition-colors"
          >
            ⏹ 停止抓包
          </button>
        ) : (
          <button
            disabled={!selected || !depsReady}
            onClick={onStartCapture}
            className="w-full bg-accent hover:bg-accent-hover disabled:bg-gray-800 disabled:text-gray-600 text-white rounded py-2 text-sm font-medium transition-colors"
          >
            ▶ 开始抓包
          </button>
        )}
      </div>
    </aside>
  );
}

function hex(n: number) {
  return `0x${n.toString(16).toUpperCase().padStart(4, "0")}`;
}
