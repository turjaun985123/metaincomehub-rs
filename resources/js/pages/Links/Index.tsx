import Layout from '../../components/Layout';
import { ApkCard, ChannelCard, EmptyNote, MethodCard, type ApkItem, type ChannelItem, type MethodItem } from './shared';

interface Props {
    apk_links: ApkItem[];
    work_methods: MethodItem[];
    channel_links: ChannelItem[];
}

function Section({ title, icon, children }: { title: string; icon: string; children: React.ReactNode }) {
    return (
        <section className="mb-10">
            <h2 className="mb-4 flex items-center gap-2 font-display text-xl font-extrabold">
                <i className={icon} style={{ color: 'var(--accent)' }} /> {title}
            </h2>
            {children}
        </section>
    );
}

/** All links hub (source links.html). */
export default function LinksIndex({ apk_links, work_methods, channel_links }: Props) {
    return (
        <Layout>
            <div className="mx-auto max-w-[860px] py-8">
                <Section title="Work Methods" icon="fas fa-play-circle">
                    {work_methods.length ? (
                        <div className="grid gap-4 sm:grid-cols-2">
                            {work_methods.map((m) => (
                                <MethodCard key={m.id} item={m} />
                            ))}
                        </div>
                    ) : (
                        <EmptyNote text="No work methods yet." />
                    )}
                </Section>
                <Section title="APK Downloads" icon="fab fa-android">
                    {apk_links.length ? (
                        <div className="grid gap-4 sm:grid-cols-2">
                            {apk_links.map((a) => (
                                <ApkCard key={a.id} item={a} />
                            ))}
                        </div>
                    ) : (
                        <EmptyNote text="No APK links yet." />
                    )}
                </Section>
                <Section title="Our Channels" icon="fas fa-share-nodes">
                    {channel_links.length ? (
                        <div className="grid gap-4 sm:grid-cols-2">
                            {channel_links.map((c) => (
                                <ChannelCard key={c.id} item={c} />
                            ))}
                        </div>
                    ) : (
                        <EmptyNote text="No channels yet." />
                    )}
                </Section>
            </div>
        </Layout>
    );
}
