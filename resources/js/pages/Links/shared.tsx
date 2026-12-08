export interface ApkItem {
    id: number;
    app_name: string;
    apk_link: string;
}

export interface MethodItem {
    id: number;
    title: string;
    video_link: string;
    thumbnail_url: string | null;
}

export interface ChannelItem {
    id: number;
    channel_name: string;
    link: string;
    icon_class: string;
}

export function ApkCard({ item }: { item: ApkItem }) {
    return (
        <a
            href={item.apk_link}
            target="_blank"
            rel="noreferrer"
            className="flex items-center gap-3 rounded-2xl p-4"
            style={{ background: 'var(--card)', border: '1px solid var(--border)', color: 'inherit' }}
        >
            <span
                className="flex h-11 w-11 shrink-0 items-center justify-center rounded-xl text-xl"
                style={{ background: 'var(--accent-dim)', color: 'var(--accent)' }}
            >
                <i className="fab fa-android" />
            </span>
            <span className="min-w-0 flex-1">
                <span className="block truncate font-display font-bold">{item.app_name}</span>
                <span className="block text-xs" style={{ color: 'var(--muted)' }}>
                    Download APK
                </span>
            </span>
            <i className="fas fa-download" style={{ color: 'var(--accent)' }} />
        </a>
    );
}

export function MethodCard({ item }: { item: MethodItem }) {
    return (
        <a
            href={item.video_link}
            target="_blank"
            rel="noreferrer"
            className="block overflow-hidden rounded-2xl"
            style={{ background: 'var(--card)', border: '1px solid var(--border)', color: 'inherit' }}
        >
            {item.thumbnail_url && (
                <img
                    src={item.thumbnail_url}
                    alt={item.title}
                    loading="lazy"
                    className="aspect-video w-full object-cover"
                />
            )}
            <span className="block p-4 font-display text-sm font-bold">{item.title}</span>
        </a>
    );
}

export function ChannelCard({ item }: { item: ChannelItem }) {
    return (
        <a
            href={item.link}
            target="_blank"
            rel="noreferrer"
            className="flex items-center gap-3 rounded-2xl p-4"
            style={{ background: 'var(--card)', border: '1px solid var(--border)', color: 'inherit' }}
        >
            <span
                className="flex h-11 w-11 shrink-0 items-center justify-center rounded-xl text-xl"
                style={{ background: 'var(--accent-dim)', color: 'var(--accent)' }}
            >
                <i className={item.icon_class} />
            </span>
            <span className="min-w-0 flex-1 truncate font-display font-bold">{item.channel_name}</span>
            <i className="fas fa-arrow-up-right-from-square text-sm" style={{ color: 'var(--accent)' }} />
        </a>
    );
}

export function EmptyNote({ text }: { text: string }) {
    return (
        <p className="py-4 text-center text-sm" style={{ color: 'var(--muted)' }}>
            {text}
        </p>
    );
}
