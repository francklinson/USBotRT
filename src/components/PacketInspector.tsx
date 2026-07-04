import { useState } from "react";
import type { PacketSummary } from "../App";

interface Props {
  isCapturing: boolean;
  packets: PacketSummary[];
}

export default function PacketInspector({ isCapturing, packets }: Props) {
  const [selectedPacket, setSelectedPacket] = useState<number | null>(null);

  return (
    <div className="flex-1 flex flex-col min-h-0 overflow-hidden">
      <div className="flex-1 overflow-auto">
        <table className="w-full text-left border-collapse">
          <thead className="sticky top-0 bg-gray-900 z-10">
            <tr className="text-[11px] text-gray-500 border-b border-gray-800">
              <th className="py-2 px-3 font-medium">#</th>
              <th className="py-2 px-3 font-medium">时间</th>
              <th className="py-2 px-3 font-medium">端点</th>
              <th className="py-2 px-3 font-medium">方向</th>
              <th className="py-2 px-3 font-medium">功能</th>
              <th className="py-2 px-3 font-medium">长度</th>
              <th className="py-2 px-3 font-medium">信息</th>
            </tr>
          </thead>
          <tbody className="text-xs font-mono">
            {packets.map((pkt) => (
              <tr
                key={pkt.no}
                onClick={() => setSelectedPacket(pkt.no)}
                className={`border-b border-gray-800/50 cursor-pointer transition-colors ${
                  selectedPacket === pkt.no
                    ? "bg-blue-900/20 hover:bg-blue-900/30"
                    : "hover:bg-gray-900/50"
                }`}
              >
                <td className="py-1.5 px-3 text-gray-400">{pkt.no}</td>
                <td className="py-1.5 px-3 text-gray-500">{pkt.time}</td>
                <td className="py-1.5 px-3 text-gray-300">0x{pkt.endpoint.toString(16).padStart(2, "0")}</td>
                <td className="py-1.5 px-3">
                  <span
                    className={`px-1.5 py-0.5 rounded text-[10px] ${
                      pkt.direction === "IN"
                        ? "bg-green-900/30 text-green-400"
                        : "bg-blue-900/30 text-blue-400"
                    }`}
                  >
                    {pkt.direction}
                  </span>
                </td>
                <td className="py-1.5 px-3 text-gray-300">{pkt.function}</td>
                <td className="py-1.5 px-3 text-gray-400">{pkt.length}</td>
                <td className="py-1.5 px-3 text-gray-500 truncate max-w-[200px]">{pkt.info}</td>
              </tr>
            ))}

            {packets.length === 0 && (
              <tr>
                <td colSpan={7}>
                  <div className="flex flex-col items-center justify-center py-20 text-gray-400">
                    <div className="text-3xl mb-3">📡</div>
                    <div className="text-sm font-medium">
                      {isCapturing ? "等待数据包..." : "开始抓包即可查看数据包"}
                    </div>
                  </div>
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>

      {selectedPacket !== null && (
        <div className="shrink-0 border-t border-gray-800 bg-gray-900/50 p-3 text-xs">
          <div className="flex items-center justify-between mb-2">
            <span className="font-medium text-gray-300">数据包详情 #{selectedPacket}</span>
            <button
              onClick={() => setSelectedPacket(null)}
              className="text-gray-500 hover:text-gray-300"
            >
              关闭
            </button>
          </div>
          <div className="text-gray-500">选中数据包的原始字节将在后续版本显示。</div>
        </div>
      )}
    </div>
  );
}
