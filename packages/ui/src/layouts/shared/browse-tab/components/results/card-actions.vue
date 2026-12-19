<script setup lang="ts">
import { MoreHorizontalIcon } from '@modrinth/assets'
import { ref } from 'vue'

import { Button, ButtonGroup, IconButton } from '#ui/components/base/buttons'

import type { CardAction } from '../../types'

defineProps<{
	actions: CardAction[]
}>()

const hoveredKey = ref<string | null>(null)
const focusedKey = ref<string | null>(null)

function isHoverActive(action: CardAction) {
	if (action.disabled) return false
	if (!action.hoverLabel && !action.hoverIcon && !action.hoverColor) return false
	return hoveredKey.value === action.key || focusedKey.value === action.key
}

function actionColor(action: CardAction) {
	return isHoverActive(action) ? (action.hoverColor ?? action.color) : action.color
}

function buttonType(action: CardAction) {
	if (action.type === 'transparent') return 'quiet'
	if (action.type === 'outlined') return 'outlined'
	return actionColor(action) ? 'colored' : 'base'
}

function buttonColor(action: CardAction) {
	return buttonType(action) === 'base' ? undefined : actionColor(action)
}

function buttonInteraction(action: CardAction) {
	return action.type === 'outlined' && action.hoverColor ? 'filled' : undefined
}

function actionIcon(action: CardAction) {
	return isHoverActive(action) ? (action.hoverIcon ?? action.icon) : action.icon
}

function actionLabel(action: CardAction) {
	return isHoverActive(action) ? (action.hoverLabel ?? action.label) : action.label
}
</script>

<template>
	<div class="flex gap-2">
		<template v-for="action in actions" :key="action.key">
			<IconButton
				v-if="action.circular"
				v-tooltip="action.tooltip"
				:type="buttonType(action)"
				:color="buttonColor(action)"
				:interaction="buttonInteraction(action)"
				:label="actionLabel(action) || action.tooltip || action.key"
				:disabled="action.disabled"
				@pointerenter="hoveredKey = action.key"
				@pointerleave="hoveredKey = hoveredKey === action.key ? null : hoveredKey"
				@focus="focusedKey = action.key"
				@blur="focusedKey = focusedKey === action.key ? null : focusedKey"
				@click.stop="action.onClick"
			>
				<component :is="actionIcon(action)" :class="action.iconClass" aria-hidden="true" />
			</IconButton>
			<ButtonGroup v-else>
				<Button
					v-tooltip="action.tooltip"
					class="split-transition"
					:class="{ '!rounded-r-xl': action.dropdown?.hidden }"
					:type="buttonType(action)"
					:color="buttonColor(action)"
					:interaction="buttonInteraction(action)"
					:disabled="action.disabled"
					@pointerenter="hoveredKey = action.key"
					@pointerleave="hoveredKey = hoveredKey === action.key ? null : hoveredKey"
					@focus="focusedKey = action.key"
					@blur="focusedKey = focusedKey === action.key ? null : focusedKey"
					@click.stop="action.onClick"
				>
					<component :is="actionIcon(action)" :class="action.iconClass" aria-hidden="true" />
					<span v-if="action.hoverLabel && action.hoverLabel !== action.label" class="inline-grid">
						<span class="col-start-1 row-start-1">{{ actionLabel(action) }}</span>
						<span aria-hidden="true" class="invisible col-start-1 row-start-1">
							{{ isHoverActive(action) ? action.label : action.hoverLabel }}
						</span>
					</span>
					<template v-else>{{ action.label }}</template>
				</Button>
				<IconButton
					v-if="action.dropdown"
					v-tooltip="action.disabled || action.dropdown.hidden ? undefined : action.dropdown.label"
					class="split-transition overflow-hidden"
					:class="{ 'pointer-events-none !ms-0 !w-0 !opacity-0': action.dropdown.hidden }"
					:type="buttonType(action)"
					:color="buttonColor(action)"
					:label="action.dropdown.label"
					:circular="false"
					:disabled="action.disabled || action.dropdown.hidden"
					:aria-hidden="action.dropdown.hidden || undefined"
					:tabindex="action.dropdown.hidden ? -1 : undefined"
					@pointerenter="action.dropdown.onHover?.()"
					@focus="action.dropdown.onHover?.()"
					@click.stop="action.dropdown.onClick"
				>
					<MoreHorizontalIcon aria-hidden="true" />
				</IconButton>
			</ButtonGroup>
		</template>
	</div>
</template>

<style scoped>
.split-transition {
	transition-property: background-color, color, box-shadow, opacity, border-radius;
	transition-duration: 200ms;
	transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1);
}
</style>
