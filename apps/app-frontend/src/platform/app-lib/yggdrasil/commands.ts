import { invoke } from '@tauri-apps/api/core'

export interface YggdrasilServer {
	api_root: string
	name: string
}

export interface YggdrasilProfile {
	id: string
	name: string
}

export interface YggdrasilAccount {
	account_id: string
	profile: YggdrasilProfile
	server: YggdrasilServer
	active: boolean
	auth_provider: 'yggdrasil'
}

export interface YggdrasilProfileTextures {
	skin: string | null
	cape: string | null
	slim: boolean
}

type LoginResult =
	| { status: 'signed_in'; account: YggdrasilAccount }
	| { status: 'select_profile'; request_id: string; profiles: YggdrasilProfile[] }

export function inspectYggdrasilServer(address: string): Promise<YggdrasilServer> {
	return invoke('plugin:noctrinth-yggdrasil-auth|inspect_server', { address })
}

export function signInToYggdrasil(
	apiRoot: string,
	username: string,
	password: string,
): Promise<LoginResult> {
	return invoke('plugin:noctrinth-yggdrasil-auth|login', { apiRoot, username, password })
}

export function selectYggdrasilProfile(
	requestId: string,
	profileId: string,
): Promise<YggdrasilAccount> {
	return invoke('plugin:noctrinth-yggdrasil-auth|select_profile', { requestId, profileId })
}

export function cancelYggdrasilLogin(requestId: string): Promise<void> {
	return invoke('plugin:noctrinth-yggdrasil-auth|cancel_login', { requestId })
}

export function listYggdrasilAccounts(): Promise<YggdrasilAccount[]> {
	return invoke('plugin:noctrinth-yggdrasil-auth|users')
}

export function getYggdrasilProfileTextures(accountId: string): Promise<YggdrasilProfileTextures> {
	return invoke('plugin:noctrinth-yggdrasil-auth|profile_textures', { accountId })
}

export function uploadYggdrasilSkin(
	accountId: string,
	texturePng: Uint8Array,
	slim: boolean,
): Promise<YggdrasilProfileTextures> {
	return invoke('plugin:noctrinth-yggdrasil-auth|upload_skin', {
		accountId,
		texturePng: Array.from(texturePng),
		slim,
	})
}

export function resetYggdrasilSkin(accountId: string): Promise<YggdrasilProfileTextures> {
	return invoke('plugin:noctrinth-yggdrasil-auth|reset_skin', { accountId })
}

export function setDefaultYggdrasilAccount(accountId: string): Promise<void> {
	return invoke('plugin:noctrinth-yggdrasil-auth|set_default_user', { accountId })
}

export function removeYggdrasilAccount(accountId: string): Promise<void> {
	return invoke('plugin:noctrinth-yggdrasil-auth|remove', { accountId })
}
