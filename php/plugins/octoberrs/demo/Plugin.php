<?php namespace OctoberRs\Demo;

use System\Classes\PluginBase;

/**
 * OctoberRs.Demo: the October v4 twin of October RS's demo components (ADR 0013).
 * Our own code, written from October's public plugin documentation (see README.md).
 */
class Plugin extends PluginBase
{
    public function pluginDetails()
    {
        return [
            'name' => 'October RS Demo',
            'description' => 'blogPosts, blogPost and contactForm, mirroring October RS for fixture capture and benchmarks.',
            'author' => 'October RS',
            'icon' => 'icon-leaf',
        ];
    }

    public function register()
    {
        $this->registerConsoleCommand('octoberrs.demo-seed', \OctoberRs\Demo\Console\DemoSeed::class);
    }

    public function registerComponents()
    {
        return [
            \OctoberRs\Demo\Components\BlogPosts::class => 'blogPosts',
            \OctoberRs\Demo\Components\BlogPost::class => 'blogPost',
            \OctoberRs\Demo\Components\ContactForm::class => 'contactForm',
        ];
    }
}
