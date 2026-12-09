import { Head, usePage } from '@inertiajs/react';

import Layout, { type SharedSocialLink } from '../../components/Layout';
import { ApkCard, ChannelCard, EmptyNote, MethodCard, type ApkItem, type ChannelItem, type MethodItem } from './shared';

interface Props {
    apk_links: ApkItem[];
    work_methods: MethodItem[];
    channel_links: ChannelItem[];
}

/** All links hub (source alllinks/links.html): Social → APK Downloads →
 * Work / Methods → Channels. Social links come from the shared props
 * (the original's `social_links_context` context processor). */
export default function LinksIndex({ apk_links, work_methods, channel_links }: Props) {
    const { social_links } = usePage<{ social_links: SharedSocialLink[] }>().props;

    return (
        <Layout>
            <Head title="All Links — MetaIncomeHub" />
            <div className="links-wrap">
                {social_links.length > 0 && (
                    <div className="section">
                        <h2 className="section-title">
                            <i className="fas fa-globe" /> Social
                        </h2>
                        <div className="social-row">
                            {social_links.map((link) => (
                                <a
                                    key={link.url}
                                    href={link.url}
                                    target="_blank"
                                    rel="noopener noreferrer"
                                    className="social-btn tg"
                                >
                                    <i className={link.icon_class} /> {link.platform}
                                </a>
                            ))}
                        </div>
                    </div>
                )}

                <div className="section">
                    <h2 className="section-title">
                        <i className="fas fa-mobile-screen-button" /> APK Downloads
                    </h2>
                    {apk_links.length ? (
                        apk_links.map((a) => <ApkCard key={a.id} item={a} />)
                    ) : (
                        <EmptyNote text="No APK links yet." />
                    )}
                </div>

                <div className="section">
                    <h2 className="section-title">
                        <i className="fas fa-briefcase" /> Work / Methods
                    </h2>
                    {work_methods.length ? (
                        work_methods.map((m) => <MethodCard key={m.id} item={m} />)
                    ) : (
                        <EmptyNote text="No work methods yet." />
                    )}
                </div>

                <div className="section">
                    <h2 className="section-title">
                        <i className="fas fa-link" /> Channels
                    </h2>
                    {channel_links.length ? (
                        channel_links.map((c) => <ChannelCard key={c.id} item={c} />)
                    ) : (
                        <EmptyNote text="No channels yet." />
                    )}
                </div>
            </div>
        </Layout>
    );
}
