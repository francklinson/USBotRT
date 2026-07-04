import PacketInspector from "./PacketInspector";
import type { PacketSummary } from "../App";

interface Props {
  isCapturing: boolean;
  packetCount: number;
  byteCount: number;
  recentPackets: PacketSummary[];
}

export default function CaptureView({ isCapturing, packetCount, byteCount, recentPackets }: Props) {
  const dataMB = (byteCount / (1024 * 1024)).toFixed(2);

  return (
    <main className="flex-1 flex flex-col bg-gray-950 min-w-0">
      <div className="p-3 border-b border-gray-800 flex items-center justify-between shrink-0">
        <div className="flex items-center gap-3">
          <h2 className="text-sm font-semibold uppercase tracking-wider text-gray-400">
            抓包日志
          </h2>
          {isCapturing ? (
            <span className="text-xs text-green-400 flex items-center gap-1">
              <span className="w-2 h-2 bg-green-500 rounded-full pulse-recording" />
              采集中
            </span>
          ) : (
            <span className="text-xs text-gray-500 flex items-center gap-1">
              <span className="w-2 h-2 bg-gray-500 rounded-full" />
              已停止
            </span>
          )}
        </div>
        <div className="flex gap-4 text-[11px] text-gray-500">
          <span>
            数据包: <span className="text-gray-300 font-mono">{packetCount.toLocaleString()}</span>
          </span>
          <span>
            数据量: <span className="text-gray-300 font-mono">{dataMB} MB</span>
          </span>
        </div>
      </div>

      <PacketInspector isCapturing={isCapturing} packets={recentPackets} />
    </main>
  );
}
