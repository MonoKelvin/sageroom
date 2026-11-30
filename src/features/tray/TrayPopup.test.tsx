import { act, render, screen } from "@testing-library/react"
import { beforeEach, describe, expect, it, vi } from "vitest"
import { inboxConversation, inboxSummary, snapshot } from "@/features/chat/chat.test-fixtures"
import { ipc } from "@/app/ipc"
import { TrayPopup } from "./TrayPopup"

vi.mock("@/app/ipc", () => ({ ipc: { trayOpenMain: vi.fn() } }))
vi.mock("@/app/useAppearance", () => ({ useAppearance: () => {} }))

describe("托盘面板数据加载", () => {
  beforeEach(() => {
    delete window.__TRAY_DATA__
    vi.mocked(ipc.trayOpenMain).mockReset().mockResolvedValue({ opened: true })
  })

  it("首帧显示 Rust 注入的未读会话并隐藏已读会话", () => {
    window.__TRAY_DATA__ = {
      generation: "gen-from-rust",
      appearance: snapshot().appearance,
      summary: inboxSummary([
        inboxConversation({ id: "unread", unread_count: 3, latest_preview: "今晚打游戏" }),
        inboxConversation({ id: "read", unread_count: 0, latest_preview: "已经读过" }),
      ]),
    }
    render(<TrayPopup />)
    expect(screen.getByText(/今晚打游戏/)).toBeInTheDocument()
    expect(screen.queryByText(/已经读过/)).not.toBeInTheDocument()
  })

  it("点击会话用 Rust 注入的世代和消息序号唤回主窗口", async () => {
    window.__TRAY_DATA__ = {
      generation: "gen-from-rust",
      appearance: snapshot().appearance,
      summary: inboxSummary([inboxConversation({ id: "room-click", unread_count: 1, latest_seq: "7" })]),
    }
    render(<TrayPopup />)
    await act(async () => { screen.getByRole("button").click() })
    expect(ipc.trayOpenMain).toHaveBeenCalledWith({
      data_generation_id: "gen-from-rust",
      conversation_id: "room-click",
      through_seq: "7",
    })
  })

  it("打开失败时显示原因", async () => {
    vi.mocked(ipc.trayOpenMain).mockRejectedValueOnce(new Error("permission denied"))
    window.__TRAY_DATA__ = {
      generation: "gen-from-rust",
      appearance: snapshot().appearance,
      summary: inboxSummary([inboxConversation({ unread_count: 1 })]),
    }
    render(<TrayPopup />)
    await act(async () => { screen.getByRole("button").click() })
    expect(screen.getByRole("alert")).toHaveTextContent("permission denied")
  })
})
