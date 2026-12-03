const latinKeys = "qwertyuiop[]asdfghjkl;'zxcvbnm,./`"
const cyrillicKeys = 'йцукенгшщзхъфывапролджэячсмитьбю.ё'

export function normalizeSearchText(text: string): string {
	return text.normalize('NFKC').toLowerCase().replaceAll('ё', 'е').trim()
}

function swapKeys(text: string, from: string, to: string): string {
	return Array.from(text.toLowerCase(), (character) => {
		const index = from.indexOf(character)
		return index < 0 ? character : to[index]!
	}).join('')
}

/** One fallback is enough for a remote search. Keep words already in the target alphabet. */
export function alternateSearchLayout(query: string): string | undefined {
	const normalized = query.normalize('NFKC')
	const latinCount = normalized.match(/[a-z]/gi)?.length ?? 0
	const cyrillicCount = normalized.match(/[а-яё]/gi)?.length ?? 0
	if (!latinCount && !cyrillicCount) return undefined
	const targetCyrillic = cyrillicCount === 0 || (latinCount > 0 && cyrillicCount >= latinCount)
	const sourceLetters = targetCyrillic ? /[a-z]/i : /[а-яё]/i
	const targetLetters = targetCyrillic ? /[а-яё]/i : /[a-z]/i
	const words = normalized
		.trim()
		.split(/\s+/)
		.map((word) => {
			if (!sourceLetters.test(word) || targetLetters.test(word)) return word
			return targetCyrillic
				? swapKeys(word, latinKeys, cyrillicKeys)
				: swapKeys(word, cyrillicKeys, latinKeys)
		})
	const alternate = [...new Set(words.map((word) => word.toLowerCase()))].join(' ')
	return normalizeSearchText(alternate) === normalizeSearchText(query) ? undefined : alternate
}

export function createSearchMatcher(
	query: string,
	mode: 'substring' | 'prefix' = 'substring',
): (...values: (string | null | undefined)[]) => boolean {
	const trimmed = query.trim()
	if (!trimmed) return () => true
	const words = trimmed.split(/\s+/)
	const terms = words.map((word) => {
		const alternate = alternateSearchLayout(word)
		return [normalizeSearchText(word), ...(alternate ? [normalizeSearchText(alternate)] : [])]
	})
	return (...values: (string | null | undefined)[]): boolean => {
		const text = values.map((value) => normalizeSearchText(value ?? ''))
		const searchable =
			mode === 'prefix' ? text.flatMap((value) => value.split(/[^\p{L}\p{N}.+-]+/u)) : text
		return terms.every((alternatives) =>
			searchable.some((value) =>
				alternatives.some((term) =>
					mode === 'prefix' ? value.startsWith(term) : value.includes(term),
				),
			),
		)
	}
}
