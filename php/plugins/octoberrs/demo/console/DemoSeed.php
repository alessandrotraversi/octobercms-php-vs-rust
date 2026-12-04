<?php namespace OctoberRs\Demo\Console;

use Db;
use Illuminate\Console\Command;

/**
 * octoberrs:demo-seed: resets the demo tables and loads seed/demo-posts.json, the synced copy of
 * shared/seed/demo-posts.json, so October v4 holds the same rows as October RS (ADR 0019).
 */
class DemoSeed extends Command
{
    protected $signature = 'octoberrs:demo-seed';

    protected $description = 'Reset demo_posts and demo_messages from the shared seed file.';

    public function handle()
    {
        $path = __DIR__ . '/../seed/demo-posts.json';
        $posts = is_file($path) ? json_decode((string) file_get_contents($path), true) : null;
        if (!is_array($posts)) {
            $this->error("seed file missing or invalid: {$path}");
            return 1;
        }

        Db::transaction(function () use ($posts) {
            Db::table('demo_messages')->delete();
            Db::table('demo_posts')->delete();
            foreach ($posts as $post) {
                Db::table('demo_posts')->insert([
                    'id' => $post['id'],
                    'title' => $post['title'],
                    'slug' => $post['slug'],
                    'excerpt' => $post['excerpt'],
                    'content_html' => $post['content_html'],
                    'published_at' => gmdate('Y-m-d H:i:s', strtotime($post['published_at'])),
                ]);
            }
        });

        $this->line(sprintf('seeded %d demo posts, 0 demo messages', count($posts)));
        return 0;
    }
}
