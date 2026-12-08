import type { ContentItem } from '@modrinth/ui'
import { invoke } from '@tauri-apps/api/core'

export function getRecommendedJavaVersion(instanceId: string): Promise<number> {
	return invoke('plugin:instance|instance_get_recommended_java_version', { instanceId })
}

export function getIndexedLinkedModpackContent(instanceId: string): Promise<ContentItem[]> {
	return invoke('plugin:instance|instance_get_linked_modpack_content', {
		instanceId,
		indexedOnly: true,
	})
}
