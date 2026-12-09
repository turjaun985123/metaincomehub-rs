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

/** Card markup carried over from the original alllinks templates
 * (links.html / apk_links.html / work_methods.html / channel_links.html);
 * the classes live in resources/css/app.css (.links-wrap scope). */

export function ApkCard({ item }: { item: ApkItem }) {
    return (
        <div className="link-card">
            <div className="icon-wrap">
                <i className="fas fa-download" />
            </div>
            <div className="info">
                <div className="name">{item.app_name}</div>
            </div>
            <a href={item.apk_link} target="_blank" rel="noopener noreferrer" className="action-btn">
                <i className="fas fa-download" /> Download
            </a>
        </div>
    );
}

export function MethodCard({ item }: { item: MethodItem }) {
    return (
        <div className="method-card">
            <div className="method-body">
                {item.thumbnail_url ? (
                    <img src={item.thumbnail_url} alt={item.title} className="thumb" loading="lazy" />
                ) : (
                    <div className="no-thumb">
                        <i className="fas fa-play" />
                    </div>
                )}
                <div className="method-info">
                    <div className="name">{item.title}</div>
                    <a href={item.video_link} target="_blank" rel="noopener noreferrer" className="watch-btn">
                        <i className="fas fa-play" /> Watch Video
                    </a>
                </div>
            </div>
        </div>
    );
}

export function ChannelCard({ item }: { item: ChannelItem }) {
    return (
        <div className="link-card">
            <div className="icon-wrap">
                <i className={item.icon_class} />
            </div>
            <div className="info">
                <div className="name">{item.channel_name}</div>
            </div>
            <a href={item.link} target="_blank" rel="noopener noreferrer" className="action-btn">
                <i className="fas fa-arrow-right" /> Join
            </a>
        </div>
    );
}

export function EmptyNote({ text }: { text: string }) {
    return <p className="empty">{text}</p>;
}
