import type { SearchScope, SourceId } from '@/config/sources'
export type { SourceId, SearchScope }

export interface ComicItem {
  source: SourceId
  id: string
  title: string
  /** 列表项可能拿不到作者(niacg 为空) */
  author?: string
  thumbnail: string
  category: string
  categoryId: number
  tags: string[]
  likes: string
  link: string
  /** 总页数(哔咔 API 提供;niacg 无此数据,为 0/缺省) */
  pages?: number
}

export interface ComicDetail {
  source: SourceId
  id: string
  title: string
  thumbnail: string
  category: string
  categoryId: number
  author: string
  works: string[]
  characters: string[]
  tags: string[]
  likes: string
  episodes: Episode[]
  images: string[]
  /** 哔咔服务器端点赞/收藏状态;niacg 恒 false */
  isLiked?: boolean
  isFavourite?: boolean
}

export interface Episode {
  order: number
  title: string
}

export interface PaginationInfo {
  current: number
  total: number
  hasNext: boolean
  hasPrev: boolean
}

export interface ComicImagesResult {
  images: string[]
  pagination: PaginationInfo
}

export interface SearchParams {
  source: SearchScope
  keyword: string
  classid: number
  show?: string
  tempid?: string
}

export interface ParsedTitle {
  author: string
  workName: string
  chapters: number[]
  hasExtra: boolean
  isComplete: boolean
  rawTitle: string
  item: ComicItem
}

export interface SplitGroup {
  author: string
  workName: string
  items: ComicItem[]
  knownChapters: number[]
  missingChapters: number[]
  hasExtra: boolean
  isComplete: boolean
  isStandalone: boolean
}

export interface SearchResult {
  items: ComicItem[]
  pagination: PaginationInfo
  pageUrlTemplate: string | null
}

export interface CategoryListResult {
  items: ComicItem[]
  pagination: PaginationInfo
}

export type BlacklistMode = 'fuzzy' | 'exact' | 'single'

export interface BlacklistEntry {
  tag: string
  mode: BlacklistMode
  createdAt?: number
}

export interface FollowedAuthor {
  author: string
  followedAt: number
  lastCheckedAt: number
}

/** 关注作者作品快照(follow_works_snapshot 行;payload 为关注页约定的 JSON) */
export interface FollowWorksSnapshot {
  author: string
  payload: string
  fetchedAt: number
}

/** 应用构建信息(设置页「关于」区) */
export interface AppInfo {
  version: string
  commit: string
  /** 构建时间(epoch 毫秒;未知为 null) */
  builtAt: number | null
  platform: 'android' | 'linux'
}

/** nightly 更新检查结果 */
export interface UpdateInfo {
  updateAvailable: boolean
  latestCommit: string
  builtAt: number | null
  assetName: string
  size: number
  downloadUrl: string
  sha256Url: string
}

export interface ViewHistoryEntry {
  source: SourceId
  comicId: string
  title: string
  thumbnail: string
  categoryId: number
  author: string
  viewedAt: number
}

export interface FavoriteEntry {
  source: SourceId
  comicId: string
  title: string
  thumbnail: string
  categoryId: number
  author: string
  createdAt: number
}

export interface BikaAccountStatus {
  loggedIn: boolean
  email: string
}

/** 备份导出用账号凭据(含明文密码,仅在本机 IPC 内传递) */
export interface BikaCredentials {
  email: string
  password: string
}

/** 视频卡片(fs1/Jable 系) */
export interface VideoCard {
  /** 番号(小写),详情 id;中字变体带 -chinese-subtitle 后缀 */
  code: string
  title: string
  thumbnail: string
  views: string
  likes: string
  /** 中文字幕变体 */
  chinese?: boolean
  /** 时长(fs1 封面遮罩 label,如「2:51:49」;missav 列表无,为空串) */
  duration?: string
}

export interface VideoListResult {
  items: VideoCard[]
  pagination: PaginationInfo
}

export interface VideoDetail {
  code: string
  title: string
  tags: string[]
  m3u8: string
  /** 播放来源:fs1(优先)或 missav(兜底) */
  provider?: string
  /** 中文字幕版本 */
  chinese?: boolean
  /** 发行厂商(missav 详情页解析;fs1 无此元数据为空) */
  studio?: string
  /** 女优名列表(兼容字段,与 actresses 同源) */
  actors?: string[]
  /** 以下来自 missav 元数据区(fs1 线路按同番号从 missav 补齐) */
  makers?: VideoMetaLink[]
  actresses?: VideoMetaLink[]
  /** 男优 */
  maleActors?: VideoMetaLink[]
  series?: VideoMetaLink[]
  directors?: VideoMetaLink[]
  labels?: VideoMetaLink[]
  /** 类型条目(genres 路由 id + 展示名):标签点击按 id 检索;tags 兼容字段只有展示名 */
  genres?: VideoMetaLink[]
  releaseDate?: string | null
}

/** 影片元数据条目:kind + id 对应 missav 列表页,用于相似影片与关注 */
export interface VideoMetaLink {
  /** maker / actress / actor / series / director / label / genre */
  kind: string
  id: string
  name: string
}

/** 视频关注条目(video_follow_list;follow_target 统一表) */
export interface FollowTargetEntry {
  source: string
  kind: string
  targetId: string
  displayName: string
  followedAt: number
}

/** 可关注目标(video_follow_targets;厂商/女优列表条目) */
export interface FollowTargetItem {
  targetId: string
  displayName: string
  /** 作品数(站点提供则有,可选) */
  workCount?: number
}

/** 全局历史条目(item_history 表;视频/小说写入,漫画走存量 view_history) */
export interface ItemHistoryEntry {
  source: string
  kind: string
  itemId: string
  title: string
  viewedAt: number
  /** 进度 JSON 字符串(小说:{"chapter":N,"page":N};视频:{"position":秒数}) */
  progress?: string
  /** 封面(视频为 fourhoi 构造 URL;漫画存量自带;小说无) */
  thumbnail?: string
}
