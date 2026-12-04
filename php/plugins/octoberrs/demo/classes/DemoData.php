<?php namespace OctoberRs\Demo\Classes;

use Db;

/**
 * Queries on the demo tables, shaped like October RS's component values (spec §3).
 */
class DemoData
{
    /**
     * Posts for one page, newest first unless $ascending, with an id tiebreaker so every
     * database returns the same order (PRD F01). Returns [rows, total].
     */
    public static function listPosts(int $offset, int $limit, bool $ascending): array
    {
        $direction = $ascending ? 'asc' : 'desc';
        $rows = Db::table('demo_posts')
            ->orderBy('published_at', $direction)
            ->orderBy('id', $direction)
            ->offset($offset)
            ->limit($limit)
            ->get(['id', 'title', 'slug', 'excerpt', 'published_at']);

        return [$rows->all(), (int) Db::table('demo_posts')->count()];
    }

    public static function findPost(string $slug): ?object
    {
        return Db::table('demo_posts')
            ->where('slug', $slug)
            ->first(['id', 'title', 'slug', 'excerpt', 'content_html', 'published_at']);
    }

    public static function storeMessage(string $name, string $email, string $message): void
    {
        Db::table('demo_messages')->insert([
            'name' => $name,
            'email' => $email,
            'message' => $message,
            'created_at' => gmdate('Y-m-d H:i:s'),
        ]);
    }

    /**
     * `Y-m-d H:i:s` in UTC, whatever form the database returned.
     */
    public static function sqlTime($value): string
    {
        return gmdate('Y-m-d H:i:s', strtotime((string) $value . ' UTC'));
    }
}
