import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { DependencyStatus } from "../App";

interface Props {
  deps: DependencyStatus;
  onClose: () => void;
  onRefresh: () => void;
}

export default function SetupWizard({ deps, onClose, onRefresh }: Props) {
  const [installing, setInstalling] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const install = async (what: "npcap" | "usbpcap") => {
    setInstalling(what);
    setError(null);
    try {
      await invoke(what === "npcap" ? "install_npcap" : "install_usbpcap");
      await onRefresh();
    } catch (e) {
      setError(String(e));
    }
    setInstalling(null);
  };

  const ready = deps.npcap_installed && deps.usbpcap_installed;

  return (
    <div className="fixed inset-0 bg-black/60 z-50 flex items-center justify-center">
      <div className="bg-gray-900 border border-gray-700 rounded-xl w-[480px] shadow-2xl">
        <div className="p-6 border-b border-gray-800">
          <h2 className="text-lg font-semibold text-white">
            {ready ? "✓ 所有驱动已就绪" : "抓包驱动设置"}
          </h2>
          <p className="text-sm text-gray-400 mt-1">
            {ready
              ? "系统已准备就绪，可以开始USB音频抓包。"
              : "以下驱动为USB总线级音频抓包所必需。"}
          </p>
        </div>

        <div className="p-6 space-y-4">
          {/* Npcap */}
          <div className="flex items-center justify-between p-3 bg-gray-800/50 rounded-lg">
            <div>
              <div className="text-sm font-medium text-white">Npcap 运行时</div>
              <div className="text-xs text-gray-500">数据包捕获库 (wpcap.dll)</div>
            </div>
            <div className="flex items-center gap-3">
              {deps.npcap_installed ? (
                <span className="text-green-500 text-sm">✓ 已安装</span>
              ) : (
                <button
                  onClick={() => install("npcap")}
                  disabled={installing !== null}
                  className="bg-accent hover:bg-accent-hover disabled:bg-gray-700 text-white text-xs px-3 py-1.5 rounded transition-colors"
                >
                  {installing === "npcap" ? "安装中..." : "安装"}
                </button>
              )}
            </div>
          </div>

          {/* USBPcap */}
          <div className="flex items-center justify-between p-3 bg-gray-800/50 rounded-lg">
            <div>
              <div className="text-sm font-medium text-white">USBPcap 驱动</div>
              <div className="text-xs text-gray-500">USB内核抓包驱动 (USBPcap.sys)</div>
            </div>
            <div className="flex items-center gap-3">
              {deps.usbpcap_installed ? (
                <span className="text-green-500 text-sm">✓ 已安装</span>
              ) : (
                <button
                  onClick={() => install("usbpcap")}
                  disabled={installing !== null}
                  className="bg-accent hover:bg-accent-hover disabled:bg-gray-700 text-white text-xs px-3 py-1.5 rounded transition-colors"
                >
                  {installing === "usbpcap" ? "安装中..." : "安装"}
                </button>
              )}
            </div>
          </div>

          {/* 接口列表 */}
          {deps.interfaces.length > 0 && (
            <div className="p-3 bg-gray-800/50 rounded-lg">
              <div className="text-sm font-medium text-white mb-2">抓包接口</div>
              {deps.interfaces.map((iface, i) => (
                <div key={i} className="text-xs text-gray-400 font-mono">
                  • {iface}
                </div>
              ))}
            </div>
          )}

          {error && (
            <div className="p-3 bg-red-900/30 border border-red-800 rounded-lg text-sm text-red-400">
              {error}
            </div>
          )}

          {!deps.usbpcap_installed && (
            <p className="text-xs text-gray-500">
              💡 需要管理员权限。USBPcap 安装后可能需要重启系统。
            </p>
          )}
        </div>

        <div className="p-4 border-t border-gray-800 flex justify-end">
          <button
            onClick={onClose}
            className="bg-surface hover:bg-surface-light text-white text-sm px-4 py-2 rounded transition-colors"
          >
            {ready ? "关闭" : "暂不设置"}
          </button>
        </div>
      </div>
    </div>
  );
}
