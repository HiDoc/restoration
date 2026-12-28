#!/usr/bin/env python3
"""Generate EcoSim's original stylized-naturalistic landscape asset pack with Blender.

Run from the repository root:
  /Applications/Blender.app/Contents/MacOS/Blender --background --python scripts/generate-landscape-assets.py -- --output-root .
"""
import argparse
import math
import os
import random
import sys
from pathlib import Path

import bpy
from mathutils import Vector


SEED = 481516
random.seed(SEED)
ROOT = Path.cwd()
OUT = ROOT / "assets" / "landscape"
PREVIEW = ROOT / ".impeccable" / "mocks" / "landscape-preview.png"

COLORS = {
    "bark": (0.20, 0.105, 0.055, 1), "birch": (0.77, 0.79, 0.69, 1),
    "birch_dark": (0.15, 0.16, 0.13, 1), "leaf": (0.16, 0.34, 0.12, 1),
    "leaf_light": (0.34, 0.50, 0.18, 1), "leaf_gold": (0.58, 0.60, 0.20, 1),
    "pine": (0.075, 0.22, 0.16, 1), "pine_light": (0.13, 0.35, 0.23, 1),
    "willow": (0.35, 0.48, 0.18, 1), "grass": (0.30, 0.47, 0.17, 1),
    "grass_light": (0.53, 0.62, 0.24, 1), "flower": (0.92, 0.77, 0.43, 1),
    "white": (0.94, 0.88, 0.70, 1), "water": (0.10, 0.42, 0.48, 1),
    "water_light": (0.25, 0.61, 0.62, 1), "stone": (0.37, 0.41, 0.36, 1),
    "stone_light": (0.54, 0.55, 0.48, 1), "soil": (0.25, 0.20, 0.13, 1),
    "rust": (0.64, 0.20, 0.095, 1), "cream": (0.89, 0.75, 0.48, 1),
    "black": (0.065, 0.075, 0.07, 1), "bee": (0.91, 0.64, 0.10, 1),
    "blue": (0.20, 0.47, 0.68, 1), "purple": (0.45, 0.34, 0.58, 1),
}


def clear_scene():
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete(use_global=False)
    for datablocks in (bpy.data.meshes, bpy.data.curves, bpy.data.actions):
        for block in list(datablocks):
            if block.users == 0:
                datablocks.remove(block)


def mat(name, color, rough=0.82, metallic=0.0):
    m = bpy.data.materials.new(name)
    m.diffuse_color = color
    m.use_nodes = True
    bs = m.node_tree.nodes.get("Principled BSDF")
    bs.inputs["Base Color"].default_value = color
    bs.inputs["Roughness"].default_value = rough
    bs.inputs["Metallic"].default_value = metallic
    return m


MATS = {k: mat(k, c, 0.21 if k.startswith("water") else 0.88) for k, c in COLORS.items()}


def assign(o, material):
    o.data.materials.append(MATS[material] if isinstance(material, str) else material)
    return o


def ico(name, loc, scale, material, subdivisions=2):
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=subdivisions, radius=1, location=loc)
    o = bpy.context.object
    o.name = name
    o.scale = scale
    assign(o, material)
    return o


def uvball(name, loc, scale, material, segments=16, rings=10):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=segments, ring_count=rings, radius=1, location=loc)
    o = bpy.context.object
    o.name = name
    o.scale = scale
    assign(o, material)
    return o


def cone_between(name, a, b, r1, r2, material, verts=9):
    a, b = Vector(a), Vector(b)
    d = b - a
    bpy.ops.mesh.primitive_cone_add(vertices=verts, radius1=r1, radius2=r2, depth=d.length, location=(a+b)/2)
    o = bpy.context.object
    o.name = name
    o.rotation_mode = "QUATERNION"
    o.rotation_quaternion = d.to_track_quat("Z", "Y")
    assign(o, material)
    return o


def mesh_object(name, verts, faces, material):
    mesh = bpy.data.meshes.new(name + "Mesh")
    mesh.from_pydata(verts, [], faces)
    mesh.materials.append(MATS[material] if isinstance(material, str) else material)
    mesh.update()
    o = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(o)
    return o


def leaf_blade(name, start, end, width, material):
    a, b = Vector(start), Vector(end)
    axis = (b-a).normalized()
    side = axis.cross(Vector((0, 0, 1)))
    if side.length < 0.1:
        side = axis.cross(Vector((1, 0, 0)))
    side.normalize()
    mid = a.lerp(b, 0.48)
    verts = [a, mid + side*width, b, mid - side*width, mid + Vector((0,0,width*.16))]
    return mesh_object(name, verts, [(0,1,4),(1,2,4),(2,3,4),(3,0,4)], material)


def trunk_tree(kind="oak", height=5.0):
    objects = []
    if kind == "birch": barkmat = "birch"
    else: barkmat = "bark"
    trunk = cone_between(kind.title()+" trunk", (0,0,0), (0.04,0,height*.66), height*.12, height*.055, barkmat, 12)
    objects.append(trunk)
    if kind == "birch":
        # Distinctive dark lenticel markings and short, high branches.
        for i in range(14):
            z = 0.25 + i * height * .042
            x = random.uniform(-.12, .12)
            mark = ico("Birch bark mark", (x, -.105, z), (.075,.018,.018), "birch_dark", 1)
            objects.append(mark)
    bcount = 5 if kind in ("oak", "birch") else 8
    for i in range(bcount):
        ang = math.tau*i/bcount + random.uniform(-.2,.2)
        z = height*(.45 + .035*(i%3))
        length = height*(.19 if kind != "willow" else .30)
        end = (math.cos(ang)*length, math.sin(ang)*length, z+height*.19)
        objects.append(cone_between(kind.title()+" branch", (0,0,z), end, height*.035, height*.012, barkmat, 7))
        if kind == "willow":
            # Long drooping sprays along the outer canopy edge.
            for j in range(5):
                p = Vector(end) + Vector((math.cos(ang)*j*.04, math.sin(ang)*j*.04, -height*(.09+j*.012)))
                objects.append(leaf_blade("Willow hanging leaf", p, p+Vector((math.cos(ang)*.10, math.sin(ang)*.10, -.20)), .045, "willow"))
    if kind == "conifer":
        # Several irregular, layered whorls make a recognizable spruce silhouette.
        for tier in range(8):
            z = height*(.19 + tier*.095)
            radius = height*(.34*(1-tier/9))
            for j in range(7):
                a = math.tau*j/7 + tier*.31
                start = (math.cos(a)*radius*.08, math.sin(a)*radius*.08, z)
                tip = (math.cos(a)*radius, math.sin(a)*radius, z-height*.12)
                objects.append(cone_between("Spruce bough", start, tip, height*.042, .005, "pine_light" if j%3==0 else "pine", 7))
        return objects
    crownmat = {"oak":"leaf", "birch":"leaf_light", "willow":"willow"}[kind]
    crown_h = height*(.40 if kind != "willow" else .35)
    radius = height*(.40 if kind != "willow" else .43)
    # Overlapping irregular lobes read as a branched broadleaf crown at game scale.
    count = 11 if kind == "oak" else 8
    for i in range(count):
        ang = math.tau*i/count
        r = radius*random.uniform(.22,.66)
        loc = (math.cos(ang)*r, math.sin(ang)*r, height*.67+random.uniform(-.10,.14)*height)
        sc = (radius*random.uniform(.42,.58), radius*random.uniform(.39,.53), crown_h*random.uniform(.35,.48))
        objects.append(ico(kind.title()+" canopy lobe", loc, sc, crownmat if i%4 else ("leaf_light" if kind=="oak" else crownmat), 2))
    for i in range(9):
        ang = i*2.4
        p = (math.cos(ang)*radius*.53, math.sin(ang)*radius*.53, height*.75+random.random()*crown_h*.5)
        objects.append(ico("Canopy leaf cluster", p, (radius*.17,radius*.12,crown_h*.17), "leaf_light" if i%3==0 else crownmat, 1))
    return objects


def bush():
    objs=[]
    for i in range(7):
        ang=math.tau*i/7
        objs.append(ico("Bush leafy mound", (math.cos(ang)*.23,math.sin(ang)*.23,.29+random.uniform(-.02,.07)), (.34,.30,.34), "leaf_light" if i%3==0 else "leaf", 2))
    return objs


def grass_tuft(flower=False):
    objs=[]
    for i in range(9):
        a=math.tau*i/9+random.uniform(-.16,.16)
        h=random.uniform(.24,.49)
        reach=random.uniform(.10,.25)
        tip=(math.cos(a)*reach,math.sin(a)*reach,h)
        objs.append(leaf_blade("Grass blade",(0,0,.02),tip,random.uniform(.025,.050),"grass_light" if i%3==0 else "grass"))
    if flower:
        for i in range(3):
            x,y=random.uniform(-.14,.14),random.uniform(-.14,.14)
            h=random.uniform(.34,.55)
            cone_between("Wildflower stem",(x,y,0),(x,y,h),.012,.008,"grass",5)
            ico("Yarrow flower head",(x,y,h),(.09,.08,.035),"flower",2)
            for j in range(5):
                ang=math.tau*j/5
                ico("Flower petal",(x+math.cos(ang)*.065,y+math.sin(ang)*.065,h),(.055,.03,.018),"white",1)
    return objs


def reeds():
    objs=[]
    for i in range(8):
        x=random.uniform(-.28,.28); y=random.uniform(-.22,.22)
        h=random.uniform(.75,1.35)
        lean=random.uniform(-.17,.17)
        objs.append(cone_between("Reed stalk",(x,y,0),(x+lean,y,h),.025,.012,"grass",6))
        if i%3==0:
            objs.append(cone_between("Cattail seed head",(x+lean,y,h*.76),(x+lean,y,h),.060,.048,"bark",7))
        for side in (-1,1):
            z=h*random.uniform(.3,.7)
            objs.append(leaf_blade("Reed leaf",(x,y,z),(x+side*.21,y,z+.22),.035,"grass_light"))
    return objs


def rocks():
    objs=[]
    for loc,sc,ma in [((-.18,0,.16),(.33,.26,.21),"stone"),((.2,.03,.11),(.23,.20,.15),"stone_light"),((0,.20,.09),(.18,.16,.12),"stone")]:
        o=ico("Weathered fieldstone",loc,sc,ma,2); o.rotation_euler=(random.random(),random.random(),random.random()); objs.append(o)
    return objs


def log_asset(dead=False):
    wood=cone_between("Fallen timber",(-.65,0,.18),(.65,.06,.18),.20,.14,"birch" if dead else "bark",10)
    objs=[wood,ico("Cut log end",(.66,.06,.18),(.03,.14,.14),"birch" if dead else "cream",2)]
    if dead:
        for i in range(5):
            a=i*1.8
            objs.append(cone_between("Snag branch",(0,0,.18),(.30*math.cos(a),.30*math.sin(a),.45),.055,.01,"bark",6))
    return objs


def standing_dead_tree():
    objs=[cone_between("Dead tree trunk",(0,0,0),(.05,0,3.25),.30,.16,"bark",10),
          cone_between("Broken leader",(.05,0,3.25),(.11,.02,3.72),.16,.035,"bark",8)]
    for angle,height,length in ((.3,1.35,.9),(2.3,1.9,.75),(4.4,2.45,.65),(5.4,1.2,.58)):
        base=(.02,0,height)
        end=(math.cos(angle)*length,math.sin(angle)*length,height+.48)
        objs.append(cone_between("Snag branch",base,end,.105,.04,"bark",7))
        objs.append(cone_between("Snapped branch tip",end,(end[0]+.10*math.cos(angle),end[1]+.10*math.sin(angle),end[2]+.15),.04,.012,"birch",6))
    return objs


def pond_asset():
    bpy.ops.mesh.primitive_circle_add(vertices=48, radius=1, fill_type="NGON", location=(0,0,.035))
    o=bpy.context.object; o.name="Still pond water"; o.scale=(1,.72,1); assign(o,"water")
    # Thin irregular earthen rim with rounded stones and emergent plants.
    objs=[o]
    for i in range(13):
        a=math.tau*i/13; r=1.02+random.uniform(-.03,.08)
        if i%2:
            objs.append(ico("Pond edge stone",(math.cos(a)*r,math.sin(a)*r*.72,.11),(.15,.13,.10),"stone_light" if i%4==1 else "stone",1))
    return objs


def mushroom():
    objs=[cone_between("Mushroom stem",(0,0,0),(0,0,.19),.045,.035,"cream",9)]
    objs.append(uvball("Mushroom cap",(0,0,.20),(.16,.15,.075),"rust",16,8))
    for i in range(5):
        a=i*1.3; objs.append(ico("Cap speck",(math.cos(a)*.085,math.sin(a)*.08,.255),(.022,.022,.012),"white",1))
    return objs


def nestbox():
    bpy.ops.mesh.primitive_cube_add(size=1, location=(0,0,.37))
    body=bpy.context.object; body.name="Nest box body"; body.dimensions=(.34,.30,.50); bpy.ops.object.transform_apply(location=False,rotation=False,scale=True); assign(body,"bark")
    roof=cone_between("Nest box pitched roof",(-.23,-.19,.64),(.23,-.19,.64),.31,.31,"birch",4); roof.rotation_euler[2]=math.pi/4
    hole=ico("Entrance dark opening",(0,-.157,.46),(.065,.018,.065),"black",2)
    return [body,roof,hole]


def animal_body(species):
    # Blender +Y maps to glTF +Z with the root's 180 degree yaw.
    objs=[]
    if species in ("robin", "reedbird"):
        base="rust" if species=="robin" else "leaf"
        accent="cream" if species=="robin" else "white"
        objs.append(uvball("Bird body",(0,0,.23),(.22,.34,.20),base))
        objs.append(uvball("Bird breast",(0,.06,.20),(.175,.26,.17),accent))
        objs.append(uvball("Bird head",(0,.23,.38),(.155,.16,.15),base))
        objs.append(cone_between("Beak",(0,.36,.37),(0,.52,.34),.055,.005,"bee",6))
        for side in (-1,1):
            objs.append(ico("Bright eye",(side*.095,.29,.42),(.025,.022,.025),"black",2))
            objs.append(cone_between("Bird foot",(side*.08,0,.045),(side*.08,.12,.045),.018,.012,"rust",5))
        for k in range(3):
            objs.append(leaf_blade("Tail feather",((k-1)*.055,-.26,.25),((k-1)*.075,-.47,.20),.035,base))
        for side in (-1,1):
            verts=[(side*.07,.06,.31),(side*.34,.08,.36),(side*.38,-.15,.26),(side*.15,-.22,.16),(side*.08,-.08,.17)]
            wing=mesh_object(("Left" if side<0 else "Right")+"Wing",verts,[(0,1,2,3,4)],base)
            for j in range(3):
                objs.append(leaf_blade("Wing feather",(side*.17,-.04+j*.06,.29),(side*(.38-j*.02),-.16-j*.015,.24-j*.025),.025,accent))
            objs.append(wing)
    elif species=="duck":
        objs.append(uvball("Duck body",(0,0,.22),(.29,.43,.20),"cream"))
        objs.append(uvball("Duck breast",(0,.17,.23),(.22,.22,.20),"white"))
        objs.append(cone_between("Duck neck",(0,.20,.28),(0,.32,.55),.085,.065,"cream",10))
        objs.append(uvball("Duck head",(0,.34,.56),(.15,.17,.15),"leaf_light"))
        objs.append(cone_between("Broad orange bill",(0,.47,.53),(0,.64,.51),.085,.045,"bee",7))
        for side in (-1,1):
            objs.append(ico("Duck eye",(side*.10,.40,.60),(.022,.02,.023),"black",2))
            objs.append(ico("Duck wing",(side*.21,-.02,.28),(.105,.27,.10),"birch",2))
            objs.append(cone_between("Duck leg",(side*.10,-.03,.06),(side*.10,.02,.10),.023,.018,"rust",6))
            objs.append(ico("Webbed foot",(side*.10,.09,.055),(.085,.12,.025),"bee",1))
    elif species=="beaver":
        objs.extend((uvball("Beaver heavy body",(0,0,.28),(.32,.44,.28),"bark"),
                     uvball("Beaver muzzle",(0,.36,.24),(.20,.20,.15),"cream"),
                     uvball("Beaver head",(0,.27,.42),(.23,.24,.20),"bark"),
                     uvball("Flat paddle tail",(0,-.37,.08),(.25,.35,.075),"bark")))
        legs={-1:[],1:[]}
        for side in (-1,1):
            objs.append(ico("Beaver ear",(side*.18,.31,.57),(.055,.05,.07),"bark",2))
            objs.append(ico("Beaver eye",(side*.15,.39,.45),(.025,.022,.025),"black",2))
            objs.append(cone_between("Ivory incisor",(side*.055,.51,.18),(side*.055,.55,.09),.028,.023,"white",6))
            for fore in (True,False):
                y=.19 if fore else -.18
                leg=cone_between(("Front" if fore else "Hind")+("Left" if side<0 else "Right")+"Leg",(side*.20,y,.20),(side*.21,y,.055),.07,.055,"bark",8)
                legs[side].append(leg)
                objs.append(ico("Beaver paw",(side*.21,y+.04,.045),(.08,.12,.045),"bark",1))
        for side in (-1,1):
            pivot=bpy.data.objects.new(("Left" if side<0 else "Right")+"LegPivot",None)
            pivot.location=(side*.2,0,.2)
            bpy.context.collection.objects.link(pivot)
            for leg in legs[side]:
                leg.parent=pivot
                leg.matrix_parent_inverse=pivot.matrix_world.inverted()
                objs.append(leg)
            objs.append(pivot)
    elif species in ("butterfly", "bumblebee"):
        bee=species=="bumblebee"
        bodymat="bee" if bee else "rust"
        objs.append(uvball("Pollinator abdomen",(0,0,.18),(.11,.25,.12),bodymat))
        objs.append(uvball("Pollinator thorax",(0,.14,.19),(.14,.15,.13),"black" if bee else "rust"))
        objs.append(uvball("Pollinator head",(0,.27,.22),(.105,.105,.10),"black" if bee else "rust"))
        if bee:
            for y in (-.08,.02,.12):
                bpy.ops.mesh.primitive_torus_add(major_radius=.1,minor_radius=.018,major_segments=16,minor_segments=6,location=(0,y,.18),rotation=(math.pi/2,0,0))
                band=bpy.context.object; band.name="Bumblebee abdomen band"; assign(band,"black"); objs.append(band)
            for side in (-1,1):
                objs.append(ico("Pollen eye",(side*.075,.30,.25),(.018,.018,.02),"white",1))
        for side in (-1,1):
            if bee:
                wing=uvball(("Left" if side<0 else "Right")+"Wing",(side*.14,.02,.30),(.16,.085,.018),"white",16,8)
            else:
                wing=uvball(("Left" if side<0 else "Right")+"Wing",(side*.22,.04,.27),(.21,.13,.025),"blue" if side<0 else "purple",16,8)
                objs.append(ico("Butterfly eyespot",(side*.28,.04,.30),(.045,.045,.012),"cream",2))
            wing.rotation_euler[1]=side*.25
            objs.append(wing)
    if species in ("robin", "reedbird", "butterfly", "bumblebee"):
        for side in (-1,1):
            pivot=bpy.data.objects.new(("Left" if side<0 else "Right")+"WingPivot",None)
            pivot.location=(side*.075,0,.25)
            bpy.context.collection.objects.link(pivot)
            wing=next(o for o in objs if o.name.startswith(("Left" if side<0 else "Right")+"Wing"))
            wing.parent=pivot
            wing.matrix_parent_inverse=pivot.matrix_world.inverted()
            objs.append(pivot)
    return objs


def set_origin_ground(root_name, objects):
    # Roots sit at ground level; all model parts share the same zero-ground coordinate system.
    root=bpy.data.objects.new(root_name,None)
    bpy.context.collection.objects.link(root)
    for o in objects:
        if o.parent is None:
            o.parent=root
    # Blender +Y front maps to glTF +Z front after the standard axis conversion.
    root.rotation_euler.z=math.pi
    root.location=(0,0,0)
    return root


def join_static_meshes(objects):
    """Join meshes sharing a material and parent, keeping animated pivots separate."""
    groups={}
    passthrough=[]
    for obj in objects:
        if obj.type!="MESH":
            passthrough.append(obj)
            continue
        material=obj.data.materials[0] if obj.data.materials else None
        groups.setdefault((obj.parent,material),[]).append(obj)
    joined=[]
    for (parent,material),meshes in groups.items():
        if len(meshes)==1:
            joined.append(meshes[0]); continue
        bpy.ops.object.select_all(action="DESELECT")
        for obj in meshes: obj.select_set(True)
        bpy.context.view_layer.objects.active=meshes[0]
        bpy.ops.object.join()
        merged=bpy.context.view_layer.objects.active
        merged.name=(material.name if material else "EcoSim")+"Geometry"
        joined.append(merged)
    return joined+passthrough


def animate(species, objects, root):
    if species in ("robin", "reedbird", "butterfly", "bumblebee"):
        bpy.context.scene.frame_start=1; bpy.context.scene.frame_end=25
        pivots=[o for o in objects if o.name.endswith("WingPivot")]
        for pivot in pivots:
            side=-1 if pivot.name.startswith("Left") else 1
            for frame,angle in ((1,-.58),(7,.58),(13,-.58),(19,.58),(25,-.58)):
                pivot.rotation_euler[1]=side*angle
                pivot.keyframe_insert(data_path="rotation_euler",frame=frame,group=pivot.name)
    elif species=="duck":
        bpy.context.scene.frame_start=1; bpy.context.scene.frame_end=33
        for frame,z in ((1,0),(9,.035),(17,0),(25,.035),(33,0)):
            root.location.z=z
            root.keyframe_insert(data_path="location",frame=frame,group="DuckSwim")
    elif species=="beaver":
        bpy.context.scene.frame_start=1; bpy.context.scene.frame_end=25
        for pivot in [o for o in objects if o.name.endswith("LegPivot")]:
            side=-1 if pivot.name.startswith("Left") else 1
            for frame,angle in ((1,-.36),(7,.36),(13,-.36),(19,.36),(25,-.36)):
                pivot.rotation_euler[0]=side*angle
                pivot.keyframe_insert(data_path="rotation_euler",frame=frame,group=pivot.name)
        for frame,z in ((1,0),(7,.025),(13,0),(19,.025),(25,0)):
            root.location.z=z
            root.keyframe_insert(data_path="location",frame=frame,group="Beaver body bob")
    bpy.context.scene.frame_set(1)


def rename_glb_animation(path, name):
    import json
    import struct
    data=path.read_bytes()
    json_len=struct.unpack_from("<I",data,12)[0]
    document=json.loads(data[20:20+json_len])
    for animation in document.get("animations",[]):
        animation["name"]=name
    payload=json.dumps(document,separators=(",",":"),ensure_ascii=False).encode("utf-8")
    payload+=b" "*((-len(payload))%4)
    rest=data[20+json_len:]
    total=12+8+len(payload)+len(rest)
    path.write_bytes(struct.pack("<III",0x46546c67,2,total)+struct.pack("<II",len(payload),0x4e4f534a)+payload+rest)


def export_one(filename, builder, species=None):
    clear_scene()
    objects=join_static_meshes(builder())
    root=set_origin_ground(filename.removesuffix(".glb"),objects)
    if species: animate(species,objects,root)
    bpy.ops.object.select_all(action="DESELECT")
    for o in [root]+objects: o.select_set(True)
    bpy.context.view_layer.objects.active=root
    bpy.ops.export_scene.gltf(filepath=str(OUT/filename), export_format="GLB", use_selection=True,
        export_yup=True, export_apply=True, export_animations=bool(species), export_animation_mode="ACTIVE_ACTIONS",
        export_materials="EXPORT", export_image_format="AUTO", export_cameras=False, export_lights=False)
    if species:
        clip="Fly" if species in ("robin","reedbird","butterfly","bumblebee") else ("Walk" if species=="beaver" else "Swim")
        rename_glb_animation(OUT/filename,clip)


def scene_floor_mat():
    return mat("Meadow turf",(0.39,.49,.26,1),.95)


def hex_tile(name, x, y, radius, color, z=0):
    verts=[]
    for zz in (z-.08,z):
        for i in range(6):
            a=math.tau*i/6+math.pi/6
            verts.append((x+radius*math.cos(a),y+radius*math.sin(a),zz))
    faces=[(5,4,3,2,1,0),(6,7,8,9,10,11)]
    for i in range(6): faces.append((i,(i+1)%6,(i+1)%6+6,i+6))
    o=mesh_object(name,verts,faces,color)
    return o


def add_camera_and_light():
    bpy.ops.object.light_add(type="AREA", location=(-7,-9,15))
    light=bpy.context.object; light.name="Soft afternoon sun"; light.data.energy=1900; light.data.shape="DISK"; light.data.size=8
    light.rotation_euler=(math.radians(25),0,math.radians(-28))
    bpy.ops.object.camera_add(location=(0,-15,22))
    cam=bpy.context.object; cam.name="Habitat overview camera"
    target=Vector((0,0,0)); cam.rotation_euler=(target-cam.location).to_track_quat("-Z","Y").to_euler()
    cam.data.type="ORTHO"; cam.data.ortho_scale=70; bpy.context.scene.camera=cam


def build_preview():
    clear_scene()
    # Flat-top 7x7 hex habitat field, with healthy woodland, wetland, meadow and a few dry scars.
    # The Bevy map uses a five-unit tile radius. Keep the preview at that true scale.
    radius=5.0; sx=radius*math.sqrt(3); sy=radius*1.5
    terrain_colors=["grass","leaf_light","grass_light","soil"]
    tiles={}
    for row in range(7):
        for col in range(7):
            x=(col-3)*sx + (row%2)*sx*.5
            y=(row-3)*sy
            # Shallow edge irregularity, varied living ground, clear patch at center-left.
            key=(row,col)
            degraded=(row in (0,6) and col in (0,1,5,6)) or (row==5 and col==0)
            c="soil" if degraded else random.choice(terrain_colors[:3])
            hex_tile("Restoration hex",x,y,radius,c,z=.03)
            tiles[key]=(x,y,degraded)
    # Connected pond chain in lower-right/central wetland.
    for r,c in ((2,4),(3,4),(3,5)):
        x,y,_=tiles[(r,c)]
        bpy.ops.mesh.primitive_circle_add(vertices=48, radius=3.85 if (r,c)!=(3,5) else 2.9, fill_type="NGON", location=(x,y,.075))
        pond=bpy.context.object; pond.name="Turquoise wetland pool"; pond.scale.y=.72; assign(pond,"water")
        for i in range(5):
            a=math.tau*i/5
            ico("Pond glint",(x+math.cos(a)*1.5,y+math.sin(a)*.85,.082),(.75,.13,.04),"water_light",1)
    # Deep green copses framing the restoration clearing.
    tree_types=[("oak",5.0),("birch",4.5),("conifer",5.6),("willow",4.1)]
    placements=[(-4.3,1.2,"oak"),(-3.4,3.1,"birch"),(-1.6,4.0,"oak"),(0.3,4.2,"conifer"),(2.4,3.8,"oak"),(4.2,2.3,"birch"),(4.4,-.1,"conifer"),(4.0,-3.0,"oak"),(2.5,-4.0,"willow"),(-1.7,-4.0,"birch"),(-4.3,-2.8,"conifer"),(-4.4,-.7,"oak"),
                (-3.8,2.1,"birch"),(-2.8,3.5,"oak"),(.9,4.1,"birch"),(3.2,3.0,"conifer"),(4.0,1.2,"oak"),(4.3,-1.7,"birch"),(3.6,-3.6,"oak"),(.9,-4.0,"birch"),(-3.1,-3.5,"oak"),(-4.0,-1.9,"birch")]
    for x,y,k in placements:
        # Reuse the authored asset constructor then move components as a unit.
        objs=trunk_tree(k, random.uniform(4.0,5.8))
        for o in objs: o.location.x+=x*5; o.location.y+=y*5
    for x,y in [(-2.5,1.8),(-1.0,3.2),(.9,3.1),(3.0,1.8),(3.0,-1.8),(-3.0,-1.6),(-2.8,2.7),(2.8,2.5),(4.0,.6),(-4.0,-2.2)]:
        for o in bush(): o.location.x+=x*5; o.location.y+=y*5
    # Meadow flowers, coarse grass clumps and more delicate wetland reeds.
    for x,y in [(-2.3,.5),(-1.0,1.5),(.0,.9),(1.8,1.7),(-.4,-1.2),(2.1,-2.3),(-2.0,-2.0),(-3.0,.8),(3.5,.2),(-1.2,-2.8),(1.0,-2.5),(2.8,-.5)]:
        for o in grass_tuft(True): o.location.x+=(x+random.uniform(-.15,.15))*5; o.location.y+=(y+random.uniform(-.15,.15))*5
    for x,y in [(.8,-.7),(2.7,-.5),(2.8,-2.7)]:
        for o in reeds(): o.location.x+=x*5; o.location.y+=y*5
    for x,y in [(-3.1,.2),(3.0,2.8),(-2.0,-3.0),(4.1,-1.2)]:
        for o in rocks(): o.location.x+=x*5; o.location.y+=y*5
    for o in standing_dead_tree(): o.location.x-=17.5; o.location.y-=4
    for o in log_asset(True): o.location.x-=13.5; o.location.y+=1.5
    for o in mushroom(): o.location.x-=7.5; o.location.y-=9
    # Readable species scale and natural little story beats around the pools.
    for name,loc in [("robin",(-1.8,.2,0)),("reedbird",(.55,1.1,0)),("duck",(1.65,-1.05,.02)),("beaver",(2.35,-1.75,0)),("butterfly",(-.1,.3,.75)),("bumblebee",(.9,1.4,.75))]:
        objs=animal_body(name)
        root=set_origin_ground("Preview "+name,objs)
        root.location=(loc[0]*5,loc[1]*5,loc[2])
        root.scale=(2.5,2.5,2.5)
        root.rotation_euler.z=random.uniform(-.4,.4)
    # Nest box on the trunk edge, mounted visibly above ground.
    for o in nestbox():
        o.location.x+=-16.75; o.location.y+=14.5; o.location.z+=2.0
    ground=scene_floor_mat()
    bpy.ops.mesh.primitive_plane_add(size=200,location=(0,0,-.12)); assign(bpy.context.object,ground)
    world=bpy.context.scene.world or bpy.data.worlds.new("Soft sky")
    bpy.context.scene.world=world; world.color=(.42,.50,.55)
    world.use_nodes=True; world.node_tree.nodes["Background"].inputs["Color"].default_value=(.48,.58,.66,1); world.node_tree.nodes["Background"].inputs["Strength"].default_value=.60
    add_camera_and_light()
    scene=bpy.context.scene
    scene.render.engine="CYCLES"; scene.cycles.samples=20; scene.cycles.use_denoising=True
    scene.render.resolution_x=1500; scene.render.resolution_y=1160; scene.render.resolution_percentage=100
    scene.render.image_settings.file_format="PNG"; scene.render.film_transparent=False
    scene.view_settings.view_transform="AgX"
    scene.render.filepath=str(PREVIEW)
    # Keep editable source versions of every exported model in a separate collection.
    library=bpy.data.collections.new("Original GLB Source Models")
    scene.collection.children.link(library)
    for index,path in enumerate(sorted(OUT.glob("*.glb"))):
        before=set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=str(path))
        imported=[o for o in bpy.data.objects if o not in before]
        for obj in imported:
            for collection in list(obj.users_collection): collection.objects.unlink(obj)
            library.objects.link(obj)
        for obj in imported:
            if obj.parent is None: obj.location.x+=110+index*8
    library.hide_render=True
    bpy.context.preferences.filepaths.save_version=0
    bpy.ops.wm.save_as_mainfile(filepath=str(OUT/"SOURCE_GENERATED.blend"))
    bpy.ops.render.render(write_still=True)


def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--output-root",default=".")
    args=parser.parse_args(sys.argv[sys.argv.index("--")+1:] if "--" in sys.argv else [])
    global ROOT, OUT, PREVIEW
    ROOT=Path(args.output_root).resolve(); OUT=ROOT/"assets"/"landscape"; PREVIEW=ROOT/".impeccable"/"mocks"/"landscape-preview.png"
    OUT.mkdir(parents=True,exist_ok=True); PREVIEW.parent.mkdir(parents=True,exist_ok=True)
    assets=[
      ("oak.glb",lambda:trunk_tree("oak",5.2),None),
      ("birch.glb",lambda:trunk_tree("birch",4.8),None),
      ("conifer.glb",lambda:trunk_tree("conifer",5.8),None),
      ("willow.glb",lambda:trunk_tree("willow",4.4),None),
      ("shrub.glb",bush,None), ("grass.glb",lambda:grass_tuft(False),None),
      ("flowers.glb",lambda:grass_tuft(True),None), ("reeds.glb",reeds,None),
      ("dead_tree.glb",standing_dead_tree,None), ("log.glb",lambda:log_asset(False),None),
      ("rocks.glb",rocks,None), ("mushrooms.glb",mushroom,None), ("pond.glb",pond_asset,None), ("nest_box.glb",nestbox,None),
      ("bird.glb",lambda:animal_body("robin"),"robin"), ("duck.glb",lambda:animal_body("duck"),"duck"),
      ("beaver.glb",lambda:animal_body("beaver"),"beaver"), ("butterfly.glb",lambda:animal_body("butterfly"),"butterfly"),
      ("bee.glb",lambda:animal_body("bumblebee"),"bumblebee"),
    ]
    for filename,builder,species in assets:
        print("Generating",filename,flush=True); export_one(filename,builder,species)
    print("Generating habitat preview",flush=True); build_preview()
    print("Asset pack complete:",len(assets),"GLBs",flush=True)


if __name__=="__main__": main()
