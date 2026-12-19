import { CheckIcon, PlusIcon, SpinnerIcon, TrashIcon } from '@modrinth/assets'

import { defineMessages, useVIntl } from '#ui/composables/i18n'
import { commonMessages } from '#ui/utils/common-messages'

import type { BrowseManagerContext } from '../providers/browse-manager'
import type { BrowseHit, BrowseInstallState, CardAction } from '../types'

const messages = defineMessages({
	chooseVersion: {
		id: 'browse.install.choose-version',
		defaultMessage: 'Choose version',
	},
})

export function useResultActions(ctx: BrowseManagerContext) {
	const { formatMessage } = useVIntl()

	function stateLabel(hit: BrowseHit, state: BrowseInstallState) {
		switch (state) {
			case 'installed':
				return formatMessage(commonMessages.installedLabel)
			case 'selected':
			case 'selected-dependency':
				return formatMessage(commonMessages.selectedLabel)
			case 'validating':
				return formatMessage(commonMessages.validatingLabel)
			case 'installing':
				return formatMessage(commonMessages.installingLabel)
			case 'idle':
				return ctx.install?.idleLabel?.(hit) ?? formatMessage(commonMessages.installButton)
		}
	}

	function installAction(hit: BrowseHit, state: BrowseInstallState): CardAction {
		const busy = state === 'installing' || state === 'validating'
		const selected = state === 'selected' || state === 'selected-dependency'
		const removable = state === 'installed' && !!ctx.install?.removable?.(hit)
		const chooseVersion = ctx.install?.chooseVersion
		const showDropdown = !!chooseVersion && !selected && chooseVersion.available(hit)

		return {
			key: 'install',
			label: stateLabel(hit, state),
			icon: busy
				? SpinnerIcon
				: selected || state === 'installed'
					? CheckIcon
					: (ctx.install?.idleIcon ?? PlusIcon),
			iconClass: busy ? 'animate-spin' : undefined,
			hoverLabel: removable
				? (ctx.install?.removeLabel ?? formatMessage(commonMessages.removeButton))
				: undefined,
			hoverIcon: removable ? TrashIcon : undefined,
			hoverColor: removable ? 'red' : undefined,
			disabled:
				busy ||
				(state === 'installed' && !removable) ||
				state === 'selected-dependency' ||
				(ctx.selection?.installing.value ?? false),
			color: selected ? 'green' : 'brand',
			type: 'outlined',
			onClick: () =>
				removable && ctx.install?.remove ? ctx.install.remove(hit) : ctx.install?.run(hit),
			dropdown: showDropdown
				? {
						label: formatMessage(messages.chooseVersion),
						hidden: state === 'installed',
						onClick: () => chooseVersion?.run(hit),
						onHover: () => chooseVersion?.prefetch?.(hit),
					}
				: undefined,
		}
	}

	return function actionsFor(hit: BrowseHit): CardAction[] {
		const state = ctx.install?.state(hit)
		return [...(state ? [installAction(hit, state)] : []), ...(ctx.actions?.(hit) ?? [])]
	}
}
