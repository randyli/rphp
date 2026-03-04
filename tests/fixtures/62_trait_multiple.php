<?php
trait Sayable {
    public function say() {
        echo "say";
    }
}

trait Walkable {
    public function walk() {
        echo "walk";
    }
}

class Human {
    use Sayable, Walkable;
}

$h = new Human();
$h->say();
$h->walk();
