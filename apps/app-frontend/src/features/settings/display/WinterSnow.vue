<script setup lang="ts">
defineProps<{ sidebarVisible: boolean }>()
</script>

<template>
	<div class="winter-snow" :class="{ 'winter-snow--sidebar': sidebarVisible }" aria-hidden="true">
		<div class="winter-snow__layer winter-snow__layer--distant"></div>
		<div class="winter-snow__layer winter-snow__layer--near"></div>
	</div>
</template>

<style scoped>
.winter-snow {
	position: fixed;
	inset: var(--top-bar-height) 0 0 var(--left-bar-width);
	z-index: 20;
	overflow: hidden;
	border-top-left-radius: var(--radius-xl);
	pointer-events: none;
}

.winter-snow--sidebar {
	right: var(--right-bar-width);
}

.winter-snow__layer {
	position: absolute;
	inset: calc(-1 * var(--snow-tile-height)) -1rem 0;
	animation: winter-fall var(--snow-duration) linear infinite;
}

.winter-snow__layer--distant {
	--snow-tile-height: 211px;
	--snow-duration: 22s;
	--snow-drift: 12px;
	background-size: 269px var(--snow-tile-height);
	background-image:
		radial-gradient(circle at 13% 27%, #d7efff85 0.6px, transparent 1.4px),
		radial-gradient(circle at 51% 76%, #d7efff75 0.7px, transparent 1.5px),
		radial-gradient(circle at 83% 44%, #d7efff95 0.6px, transparent 1.3px),
		radial-gradient(circle at 37% 9%, #d7efff75 0.7px, transparent 1.4px);
}

.winter-snow__layer--near {
	--snow-tile-height: 277px;
	--snow-duration: 16s;
	--snow-drift: -10px;
	background-size: 337px var(--snow-tile-height);
	background-image:
		radial-gradient(circle at 28% 58%, #e8f7ff88 1.2px, transparent 2.4px),
		radial-gradient(circle at 74% 14%, #e8f7ff78 0.9px, transparent 2px);
	animation-delay: -7s;
}

@keyframes winter-fall {
	0% {
		transform: translate3d(0, 0, 0);
	}
	50% {
		transform: translate3d(var(--snow-drift), calc(var(--snow-tile-height) / 2), 0);
	}
	100% {
		transform: translate3d(0, var(--snow-tile-height), 0);
	}
}

@media (prefers-reduced-motion: reduce) {
	.winter-snow__layer {
		animation: none;
	}
}
</style>
