import { lazy, type ComponentType } from "react"
import {
  IconMessageCircle,
  IconMessageCircleFilled,
  IconSettings,
  IconSettingsFilled,
  IconSparkles,
  IconSparklesFilled,
  IconUserCircle,
  IconUserFilled,
  type TablerIcon,
} from "@tabler/icons-react"
import { ChatView } from "@/features/chat/ChatView"
import type { useChatSession } from "@/features/chat/useChatSession"
import type { InboxApi } from "@/features/chat/useInbox"

const AgentsPage = lazy(() => import("@/features/agents/AgentsPage").then(({ AgentsPage }) => ({ default: AgentsPage })))
const SettingsPage = lazy(() => import("@/features/settings/SettingsPage").then(({ SettingsPage }) => ({ default: SettingsPage })))
const UserPage = lazy(() => import("@/features/user/UserPage").then(({ UserPage }) => ({ default: UserPage })))

export type PageId = "chat" | "agents" | "settings" | "user"

export type ApplicationPageProps = {
  session: ReturnType<typeof useChatSession>
  inbox: InboxApi
  active: boolean
  onNavigate: (page: PageId) => void
}

export type ApplicationPageDefinition = {
  id: PageId
  title: string
  icon: TablerIcon
  filledIcon: TablerIcon
  component: ComponentType<ApplicationPageProps>
}

export const applicationPages: readonly ApplicationPageDefinition[] = [
  { id: "chat", title: "聊天", icon: IconMessageCircle, filledIcon: IconMessageCircleFilled, component: ChatView },
  { id: "agents", title: "智能体", icon: IconSparkles, filledIcon: IconSparklesFilled, component: AgentsPage },
  { id: "settings", title: "设置", icon: IconSettings, filledIcon: IconSettingsFilled, component: SettingsPage },
  { id: "user", title: "用户", icon: IconUserCircle, filledIcon: IconUserFilled, component: UserPage },
]
