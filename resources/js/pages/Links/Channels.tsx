import Layout from '../../components/Layout';
import { ChannelCard, EmptyNote, type ChannelItem } from './shared';

export default function Channels({ channel_links }: { channel_links: ChannelItem[] }) {
    return (
        <Layout>
            <div className="mx-auto max-w-[860px] py-8">
                <h1 className="mb-5 font-display text-2xl font-extrabold">
                    Our <span style={{ color: 'var(--accent)' }}>Channels</span>
                </h1>
                {channel_links.length ? (
                    <div className="grid gap-4 sm:grid-cols-2">
                        {channel_links.map((c) => (
                            <ChannelCard key={c.id} item={c} />
                        ))}
                    </div>
                ) : (
                    <EmptyNote text="No channels yet." />
                )}
            </div>
        </Layout>
    );
}
