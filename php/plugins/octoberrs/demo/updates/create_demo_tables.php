<?php namespace OctoberRs\Demo\Updates;

use October\Rain\Database\Updates\Migration;
use Schema;

/**
 * The demo tables, with the columns of October RS's F01 migrations.
 */
class CreateDemoTables extends Migration
{
    public function up()
    {
        Schema::create('demo_posts', function ($table) {
            $table->id();
            $table->string('title', 200);
            $table->string('slug', 200)->unique();
            $table->string('excerpt', 500);
            $table->text('content_html');
            $table->timestamp('published_at');
            $table->index(['published_at', 'id']);
        });

        Schema::create('demo_messages', function ($table) {
            $table->id();
            $table->string('name', 100);
            $table->string('email', 254);
            $table->string('message', 2000);
            $table->timestamp('created_at')->useCurrent();
        });
    }

    public function down()
    {
        Schema::dropIfExists('demo_messages');
        Schema::dropIfExists('demo_posts');
    }
}
