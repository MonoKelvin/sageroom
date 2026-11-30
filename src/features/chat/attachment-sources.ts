import { useEffect, useState } from "react"
import { ipc } from "@/app/ipc"
import type { AttachmentObject } from "@/contracts/generated"

const CACHE_LIMIT = 12 * 1024 * 1024
const CACHE_ITEMS = 64
const cache = new Map<string, string>()
let cachedBytes = 0
const inflight = new Map<string, Promise<string>>()

export function formatAttachmentSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`
}

/** 交给系统默认程序打开。失败不打断聊天，也不往消息里插错误条。 */
export async function openAttachment(generation: string | null, attachment: AttachmentObject) {
  if (!generation) return
  try {
    await ipc.openAttachment({ data_generation_id: generation, attachment_id: attachment.id })
  } catch {
    // 系统层面会给出提示，这里只保证界面状态不被拖住。
  }
}

function load(generation: string, id: string): Promise<string> {
  const key = `${generation}:${id}`
  const ready = cache.get(key)
  if (ready) {
    cache.delete(key)
    cache.set(key, ready)
    return Promise.resolve(ready)
  }
  const running = inflight.get(key)
  if (running) return running
  const promise = ipc.readAttachment({ data_generation_id: generation, attachment_id: id })
    .then((data) => {
      const source = `data:${data.mime_type};base64,${data.data_base64}`
      const bytes = source.length * 2
      if (bytes <= CACHE_LIMIT) {
        cache.set(key, source)
        cachedBytes += bytes
        for (const [oldKey, oldSource] of cache) {
          if (cache.size <= CACHE_ITEMS && cachedBytes <= CACHE_LIMIT) break
          cache.delete(oldKey)
          cachedBytes -= oldSource.length * 2
        }
      }
      return source
    })
    .finally(() => inflight.delete(key))
  inflight.set(key, promise)
  return promise
}

export function useAttachmentSource(generation: string | null, id: string, enabled = true): string | null {
  const [loaded, setLoaded] = useState<{ key: string; source: string } | null>(null)
  const key = enabled && generation ? `${generation}:${id}` : null
  useEffect(() => {
    if (!key || !generation) return
    let cancelled = false
    void load(generation, id).then((source) => {
      if (!cancelled) setLoaded({ key, source })
    }).catch(() => {})
    return () => { cancelled = true }
  }, [key, generation, id])
  if (!key) return null
  return loaded?.key === key ? loaded.source : cache.get(key) ?? null
}
