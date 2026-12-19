import { createContext } from '@modrinth/ui'

export interface InstanceCreationContext {
	showCreationModal: (options?: { importMode?: boolean }) => void
	showImportModal: () => Promise<void>
}

export const [injectInstanceCreation, provideInstanceCreation] =
	createContext<InstanceCreationContext>('root', 'instanceCreation')
