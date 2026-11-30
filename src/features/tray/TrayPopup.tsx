import { useRef, useState } from "react"
import { IconUsers } from "@tabler/icons-react"
import type { Appearance, InboxSummary } from "@/contracts/generated"
import { useAppearance } from "@/app/useAppearance"
import { formatConversationTime } from "@/features/chat/message-time"
import "./tray.css"

declare global {
  interface Window {
    __TRAY_DATA__?: { generation: string; summary: InboxSummary; appearance: Appearance }
  }
}

export function TrayPopup() {
  const data = window.__TRAY_DATA__
  const [error, setError] = useState<string | null>(null)
  // 透明浮窗在指针按下后可能失焦，不能只等 click；键盘激活仍走 click。
  const opening = useRef(false)
  useAppearance(data?.appearance)

  async function open(conversationId: string, throughSeq: string) {
    if (!data || opening.current) return
    opening.current = true
    try {
      const { ipc } = await import("@/app/ipc")
      await ipc.trayOpenMain({ data_generation_id: data.generation, conversation_id: conversationId, through_seq: throughSeq })
    } catch (cause) {
      opening.current = false
      setError(cause instanceof Error ? cause.message : String(cause))
    }
  }

  const conversations = data?.summary.conversations.filter((item) => item.unread_count > 0) ?? []
  return <div className="tray-panel">
    {error
      ? <p className="tray-panel-empty" role="alert">打开失败：{error.slice(0, 100)}</p>
      : conversations.length === 0
      ? <p className="tray-panel-empty">暂无会话</p>
      : <ul className="tray-conversation-list">
        {conversations.map((item) => <li key={item.id}>
          <button
            type="button"
            className="tray-conversation"
            onPointerDown={(event) => { if (event.button === 0) { event.preventDefault(); void open(item.id, item.latest_seq) } }}
            onClick={(event) => { if (event.detail === 0) void open(item.id, item.latest_seq) }}
          >
            <span className="tray-avatar">
              <IconUsers size={18} stroke={1.5} aria-hidden="true" />
              {item.unread_count > 0 && <span className="unread-badge tray-unread-tag" data-muted={item.muted || undefined} aria-hidden="true">{item.muted ? null : item.unread_count > 99 ? "99+" : item.unread_count}</span>}
            </span>
            <span className="tray-conversation-main">
              <span className="conversation-heading">
                <strong className="conversation-heading-name">{item.name}</strong>
                {item.latest_at > 0 && <time className="conversation-heading-time">{formatConversationTime(item.latest_at)}</time>}
              </span>
              {!item.muted && <span className="conversation-preview">{item.latest_sender ? `${item.latest_sender}：` : ""}{item.latest_preview}</span>}
            </span>
          </button>
        </li>)}
      </ul>}
  </div>
}
