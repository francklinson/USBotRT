import { useState } from "react";

interface PacketEntry {
  no: number;
  time: string;
  endpoint: number;
  direction: "IN" | "OUT";
  function: string;
  length: number;
  info: string;
}

export default function PacketInspector({ isCapturing }: { isCapturing: boolean }) {
  const [selectedPacket, setSelectedPacket] = useState<number | null>(null);

  const packets: PacketEntry[] = isCapturing
    ? Array.from({ length: 12 }, (_, i) => ({
        no: i + 1,
        time:
          new Date(Date.now() - (12 - i) * 125).toLocaleTimeString("zh-CN", {
            hour12: false,
          }) +
          "." +
          String(Date.now() % 1000).padStart(3, "0"),
        endpoint: 0x83,
        direction: "IN" as const,
        function: "ISOCH",
        length: 192,
        info: `音频数据: 48采样 @ 48kHz/16位`,
      }))
    : [];

  return (
    <div className="flex-1 flex flex-col overflow-hidden">
      {/* 数据包列表 */}
      <div className="flex-1 overflow-auto">
        <table className="w-full text-xs font-mono">
          <thead className="sticky top-0 bg-gray-800 text-gray-400 uppercase tracking-wider">
            <tr className="border-b border-gray-700">
              <th className="text-left px-3 py-1.5 w-12">序号</th>
              <th className="text-left px-3 py-1.5 w-32">时间</th>
              <th className="text-left px-3 py-1.5 w-14">端点</th>
              <th className="text-left px-3 py-1.5 w-10">方向</th>
              <th className="text-left px-3 py-1.5 w-20">功能</th>
              <th className="text-right px-3 py-1.5 w-16">长度</th>
              <th className="text-left px-3 py-1.5">信息</th>
            </tr>
          </thead>
          <tbody>
            {packets.map((pkt) => (
              <tr
                key={pkt.no}
                onClick={() => setSelectedPacket(pkt.no === selectedPacket ? null : pkt.no)}
                className={`border-b border-gray-800/50 cursor-pointer transition-colors hover:bg-gray-800/30 ${
                  pkt.no === selectedPacket ? "bg-accent/10 border-l-2 border-l-accent" : ""
                }`}
              >
                <td className="px-3 py-1 text-gray-500">{pkt.no}</td>
                <td className="px-3 py-1 text-gray-400">{pkt.time}</td>
                <td className="px-3 py-1 text-blue-400">
                  0x{pkt.endpoint.toString(16).toUpperCase().padStart(2, "0")}
                </td>
                <td
                  className={`px-3 py-1 ${pkt.direction === "IN" ? "text-green-400" : "text-yellow-400"}`}
                >
                  {pkt.direction === "IN" ? "输入" : "输出"}
                </td>
                <td className="px-3 py-1 text-purple-400">{pkt.function}</td>
                <td className="px-3 py-1 text-right text-gray-400">{pkt.length}B</td>
                <td className="px-3 py-1 text-gray-300 truncate">{pkt.info}</td>
              </tr>
            ))}
            {!isCapturing && (
              <tr>
                <td colSpan={7} className="text-center py-16 text-gray-600">
                  {packets.length === 0 ? (
                    <div>
                      <div className="text-2xl mb-2">📡</div>
                      开始抓包即可查看数据包
                    </div>
                  ) : (
                    "点击数据包查看详情"
                  )}
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>

      {/* 数据包详情面板 */}
      {selectedPacket !== null && (
        <PacketDetail packet={packets.find((p) => p.no === selectedPacket)!} />
      )}
    </div>
  );
}

function PacketDetail({ packet }: { packet: PacketEntry }) {
  const [expanded, setExpanded] = useState<Record<string, boolean>>({
    header: true,
    isoch: true,
    hex: false,
  });

  const toggle = (key: string) =>
    setExpanded((prev) => ({ ...prev, [key]: !prev[key] }));

  return (
    <div className="h-64 border-t-2 border-gray-700 overflow-auto bg-gray-900">
      {/* USBPcap 头部 */}
      <div
        className="px-4 py-2 cursor-pointer hover:bg-gray-800/50 flex items-center gap-2 text-sm"
        onClick={() => toggle("header")}
      >
        <span className="text-gray-500">{expanded.header ? "▼" : "▶"}</span>
        <span className="text-blue-400 font-medium">USBPcap 数据包头</span>
        <span className="text-gray-600">(27 字节)</span>
      </div>
      {expanded.header && (
        <div className="px-8 py-2 space-y-0.5 text-xs font-mono">
          <DetailRow label="headerLen" value="27" />
          <DetailRow label="irpId" value="0x0000000000000000" />
          <DetailRow label="status" value="0x00000000 (USBD_STATUS_SUCCESS)" />
          <DetailRow label="function" value="0x0000 (URB_FUNCTION_ISOCH_TRANSFER)" />
          <DetailRow label="info" value="0x01 (方向: 设备→主机)" />
          <DetailRow label="bus" value={`${packet.endpoint >> 4 || 1}`} />
          <DetailRow label="device" value="1" />
          <DetailRow
            label="endpoint"
            value={`0x${packet.endpoint.toString(16).toUpperCase()} (输入, EP 3)`}
          />
          <DetailRow label="transfer" value="0x00 (同步传输)" />
          <DetailRow label="dataLength" value={`${packet.length}`} />
        </div>
      )}

      {/* 同步传输扩展头 */}
      <div
        className="px-4 py-2 cursor-pointer hover:bg-gray-800/50 flex items-center gap-2 text-sm border-t border-gray-800"
        onClick={() => toggle("isoch")}
      >
        <span className="text-gray-500">{expanded.isoch ? "▼" : "▶"}</span>
        <span className="text-purple-400 font-medium">同步传输扩展头</span>
        <span className="text-gray-600">(12 + 12×N 字节)</span>
      </div>
      {expanded.isoch && (
        <div className="px-8 py-2 space-y-0.5 text-xs font-mono">
          <DetailRow label="startFrame" value="0x00001234" />
          <DetailRow label="numberOfPackets" value="1" />
          <DetailRow label="errorCount" value="0" />
          <div className="text-gray-400 mt-1">数据包[0]:</div>
          <DetailRow label="  offset" value="0" />
          <DetailRow label="  length" value={`${packet.length}`} />
          <DetailRow label="  status" value="0x00000000" />
        </div>
      )}

      {/* 十六进制数据 */}
      <div
        className="px-4 py-2 cursor-pointer hover:bg-gray-800/50 flex items-center gap-2 text-sm border-t border-gray-800"
        onClick={() => toggle("hex")}
      >
        <span className="text-gray-500">{expanded.hex ? "▼" : "▶"}</span>
        <span className="text-green-400 font-medium">音频载荷 (十六进制)</span>
        <span className="text-gray-600">
          ({packet.length} 字节, 48采样 × 2声道 × 2字节)
        </span>
      </div>
      {expanded.hex && (
        <div className="px-8 py-2 text-xs font-mono text-gray-400">
          <HexDump rows={4} bytesPerRow={16} />
        </div>
      )}
    </div>
  );
}

function DetailRow({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex gap-4">
      <span className="text-gray-500 w-32 shrink-0">{label}</span>
      <span className="text-gray-300">{value}</span>
    </div>
  );
}

function HexDump({ rows, bytesPerRow }: { rows: number; bytesPerRow: number }) {
  const sampleBytes = Array.from({ length: rows * bytesPerRow }, (_, i) =>
    ((Math.sin(i * 0.5) * 0.5 + 0.5) * 255) & 0xff
  );

  return (
    <div className="space-y-0.5">
      {Array.from({ length: rows }, (_, row) => {
        const offset = row * bytesPerRow;
        const bytes = sampleBytes.slice(offset, offset + bytesPerRow);
        const hex = bytes
          .map((b) => b.toString(16).toUpperCase().padStart(2, "0"))
          .join(" ");
        const ascii = bytes
          .map((b) => (b >= 0x20 && b < 0x7f ? String.fromCharCode(b) : "."))
          .join("");
        return (
          <div key={row} className="flex gap-4">
            <span className="text-gray-600 w-20">
              {`0x${offset.toString(16).toUpperCase().padStart(4, "0")}`}
            </span>
            <span className="text-gray-300">{hex}</span>
            <span className="text-gray-500 ml-4">{ascii}</span>
          </div>
        );
      })}
    </div>
  );
}
