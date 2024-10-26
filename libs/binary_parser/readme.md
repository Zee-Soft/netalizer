# Binary Parser File Format

this the the the file that describes the layout of a binary data

## Layout

All Protocols are can be described at the root level of the file.
There are 2 main objects in the .yml file setup and fields

The following is the structure of the file in TOML notation here is the [spec](https://github.com/toml-lang/toml).

```yml
setup:
  version: 2.0.0
  hooks:
    - expression: 'frame.protocol == FrameType.Ethernet'
      location: frame.payload
      protocol: *Ethernet
Ethernet: &Ethernet
  display_struct: true
  name: Ethernet
  tag: eth
  fields:
    - long_name: Destination MAC Address
      short_name: Destination
      name: Destination
      <<: *MacAddress
      summary: true
    - long_name: Source MAC Address
      short_name: Source
      name: source
      <<: *MacAddress
      summary: true
    - name: Ether Type
      tag: type
      length: 16
      states:
        - name: IEEE802.3 Length Field
          start: 0
          end: 1500
MacAddress: &MacAddress
  length: 48
  fields:
    - name: MAC Address
      length: 48
      format: mac_address
```

The following is the structure of the file in JSON notation

```javascript
{
  setup:
  {
    version: '2.0.0',
    hooks: [
      {
        expression: 'frame.protocol == #FrameType.Ethernet',
        location: 'frame.payload'
      }
    ]
  },
  Main:
  {
    display_struct: true,
    name: 'Ethernet',
    tag: 'eth',
    fields: [
      {
        long_name: 'Destination MAC Address',
        short_name: 'Destination',
        name: 'Destination',
        type: '#MACAddress',
        summary: true
      }, {
        long_name: 'Source MAC Address',
        short_name: 'Source',
        name: 'source',
        type: '#MACAddress',
        summary: true
      },{
        name: 'Ether Type',
        tag: 'type',
        length: 16,
        state: [{
          name: 'IEEE802.3 Length Field',
          start: 0x0000,
          end: 0x05DC
        }
      ]
    }
  },
  MACAddress:
  {
    length: 48,
    fields: [
      {
        name: 'MAC Address',
        length: 48,
        format: "mac_address"
      }
    ]
  }
}
```

## Setup

contains the following attributes

* defaults : object
  * set default value for fields using name of attribute as key and default value as value for fields, states, and hooks objects. to set a value simply plase the appropreate object. here is a json example

  ```toml
    [setup.defaults.fields]
    format = 'decimal'
  ```

  ```javascript
  'setup': {
    'defaults': {
      'fields': {
        'format': 'decimal'
      }
    }
  }
  ```

* hooks: ```[Hooks]```
  * hooks hold the starting point and when and where to start decoding

* include: ```[String]``` None
  * Some protocols depend on other protocols such as MSRP this is where you list MRP as a depended. if you are not filmier MRP is a template protocol.

* version: ```String``` (Required)
  * identify the version this was made for.
  * current version is ```2.1.0```

* parameters: ```[String]``` None
  * identifies fields that must be defined for the template protocol to work.
  * this is used for template protocols such as mrp that is used by msrp and mvrp.

## Hook

* expression: ```EXPRESSION``` None
  * an expression to determine when the protocol is enabled

* location: ```HOOKTYPE``` None
  * the location in which the protocol will decode if the expression is correct
  * example will be IP protocol will point to the ethernet payload region.
  * location must be hook

* protocol : ```FIELD``` None,
  * set the starting point for the protocol

## Field

if a tag is not given the field is simply treated as a grouping hence the field will not be available in walrus

* aliases: ```[HOOKTYPE]``` None
  * alternate tag name for field. note alias names can be shared while tag must be unique

* case: ```Int```, ```None``` None
  * used if a parent field is eval type switch
  * a case of None is the default case

* collapse: ```EXPRESSION```, ```Bool``` False
  * indicate whether the field and children are visible. this is for filler, padding or reserved signals.
  * visibility is propagated to children, if you simply dont want to Propagate visibility use ```visible```.

* else_if: ```EXPRESSION``` None
  * used with if parent field contains an eval type of else_if.
  * if not set then field is treated as else instead of else if.

* enable: ```EXPRESSION```, ```Bool``` True
  * determine if a field is enabled

* endian: ```String``` "big"
  * indicates endianness of signal options ```big```  or ```little```

* fields: ```[FIELD]```
  * the fields of the protocol

* format: ```String``` "hex"
  * indicates format of signal
   ```hex``` , ```decimal``` ,```hex_decimal```,```brief```,```long```,```tf```,```mac_address```
  * (TODO) shange how summarys work by allowing  users to enter in the format them selves example ```'{.MACAddressCompany:as_string(state)}_{.MACAddressByte4}:{.MACAddressByte5}:{.MACAddressByte6}'``` will display ``` Intrepid_99:00:01

* inherit: ```Field``` None
  * inherit attributes from the toml field object.
  * It is common practice to use preprocessing ```#FieldName``` to point to the field that is typically placed in the root structure.

* length: ```EXPRESSION```, ```Int``` None
  * length of signal
  * if ```EXPRESSION``` is used a the value of the expression will be used to set length of field
  * (Undefined Behaver) ```EXPRESSION``` length and ```mask_type``` set to ```all``` will probably break something

* long_name: ```String``` None
  * explicitly declare long name
  * if tag is not listed the name attribute is used as the long_name

* loop: ```EXPRESSION```, ```Int```, ```Bool``` False
  * The behavior of this field is determined by the loop type

* loop_type: ```String``` "once"

  | types    | description |
  | -------- | -------- |
  | do_while | This loops while statement is true in the form of a do while loop, You can also write the field twice with the second instance having a while loop to achieve the same result |
  | fill     | fill the length given for the field with the protocol given. if type is not protocol this does nothing. hence this is grate for PDUs. note this compleat ignores the value given in the loop key value pair |
  | loop     | If a ```EXPRESSION``` is given in the loop tag then the result of the expression is used for the number of loop. if a ```Int``` is given n the loop then the ```Int``` is used for the number of loops |
  | once     | Apply the field only once |
  | while    | this loops while statement is true in the form of a while loop |

* memory_start : ```EXPRESSION``` None
  * used along side the memory eval_type to identify where in memory to start

* name: ```String``` None
  * name of field. this is a specificity created for laziness.
  * this field is used if explicit declaration of ```short_name```, ```long_name``` and/or ```tag``` is not used
  * ```long_name``` will simply be the value of name
  * ```short_name``` will be a camel case value of name
  * ```tag``` will be the lowercase no spaces value of name
  
* required: ```[String]``` None
  * the required fields for this field to be inherited

* short_name: ```String``` None
  * allows more specification of short name
  * if tag is not listed the name attribute is used as the short_name after removing all non alpha numerical characters

* show_state: ```Bool``` True
  * indicate state value is shows. this only applies to state signals

* state: ```[States]``` None
  * states for the field

* start: ```Int``` None
  * allows you to determine the location of the field relative to the start of the first item of the group
  * look at MACAddress as an example

* switch: ```EXPRESSION``` None
  * used when eval is set to switch to indexate the expression

* tag: ```String``` None
  * this is used as both the search key for the protocol within the code and also a look up within the WDB file
  * if tag is not listed the name attribute is used as the tag after removing all non alpha numerical characters and lower casing the name
  * if the tag is not given and the filed is type group then the field is treated as a invisible.

* type: ```String```, "uint" if no fields else "group"
  * Type determines how the fields should be treated. the following are the different types

   | type | description |
   | ------- | ----------- |
   | else_if |  States that only one of the following fields will be active. uses the fields enable flag to check which is enabled|
   | memory | TODO: allows you to define the structure of memory or structure and uses ```start``` it indicate were the encoding starts. |
   | switch | States that only one of the following fields will be active. uses the case flag to get the case. a case of None is the default case |
   | group | treat as a group of fields |
   | three_pack | Indicates that the field is a 1 byte three pack signal |
   | uint | uint field |
   | int  | int field |
   | flout | flout field |
   | string | string field. if the length is not set then the string is null terminated |
   | *toml field* | DEPRECATED inherit attributes from the toml field object. It is common practice to use preprocessing ```#FieldName``` to point to the field that is typically placed in the root structure.|

* unit: (TODO ) ```String``` None
  * the unit type of the field for display

* value (TODO ): ```EXPRESSION```, ```Int```, ```Bool``` None
  * allows user to simply set the value of field

* visible: ```EXPRESSION```, ```Bool``` True
  * indicate whether the field is visible. this is for filler, padding or reserved signals.
  * visibility is propagated to children if you simply want to hid the parent use hidden.

## States item

* name: (required) ```String``` None
  * the name of the state

* description: ```String``` None
  * description currently not used

* value: (required if start, end is not set ) ```Int``` 0
  * value of the state

* start: (required if value is not set) ```Int``` None
  * value of the state

* end:  (required if value is not set) ```Int``` None
  * value of the state

* group: (TODO) ```String```, ```[String]``` None
  * apply a group to states to be references later. this allows use check if one out of the many states in the group is True.

## Preprocessing

* Preprocessing Longhand

  pre processing allows you you access data placed in other location in the file. the is accomplished using the pound/hash sign ```#``` one example is to get a states value from another application ```'#PTP.fields.$messagetype.states.$Sync.value'```
  the following example shows how the to get the state value of the Sync state.
  as you can see the the proprocessing simply trevercess the file until it reaches a attribute that start witha ```$``` in which a tag/name lookup for the node is required to continue.

* Preprocessing Shorthand

  Instead of writing ```'#PTP.fields.$messagetype.states.$Sync.value'``` you can simply write ```'#PTP.$messagetype.$Sync.value'```
hence the first ```$``` will always look for a field and the second will always look for a state

* parameter passing

  you can pass a parameter to objects by using the parentheses.  ```#TempProtocol(name=.length)```. to access the perimeter you will use the ```#TempProtocol.name```. As you can see the params will be placed in to the name given to the left of the ```=```. you can add more prams by simply comma separating them.  note that if you pass a relative ```EXPRESSION``` the hook type will be propended with ```^.```.

  Know issue you currently can use a parameter passing object more then once

## Value Types

### ```HOOKTYPE```

Is a absolute path to a field. Example ```eth.type```.

### ```EXPRESSION```

```EXPRESSION``` is an extension to ```HOOKTYPE```

The ```EXPRESSION``` is a string representation of an expression. the expression uses c++ operators notation. for example ```5 + 6``` is a valid expression. operators and values must be separated by a space.

you can also get information for other fields using an absolute or relative path.
for example ```motor.speed + 60``` will get the speed from the motor protocol and add 60.

```EXPRESSION```s use the ```tag``` attribute of a field. if ```tag``` is not declared the ```name``` attribute is used instead. note that the ```name``` attribute cannot have spaces in it. this is because ```EXPRESSION```S cannot have spaces. hence if a ```name``` does have a space a ```tag``` should be created for that field.

relative pathing can is don by using this or parent notation.

```EXPRESSION```S also have the concept of relative pathing which points to the containing protocol this is represented using  ```.``` to start a hook. hence an example will be ```.lengthfield``` this will get the value of a child field taged as lengthfield.

to get a neighboring field value you simply using the parent operator ```^``` hence ```^.lengthfield``` will get you the  sibling  protocol value

parent protocol notation works simmiler to this notation but uses the ```^``` operator. hence the lookup will be relative to the parent protocol. you can add more ```^``` to be relative to your parent's parent protocol. ```^.^.lengthfield```

I may change the nav system to be more unix like hence using ```../``` instead of ```^.``` and ```./``` instead of simply ```.```

You can select the type of data requested by placing another colon(```:```)
following the path and then choosing a getter by default ```value``` is selected.
for example ```.lengthfield:value```.
all these operations are done at run time

| getters | description |
| ------- | ----------- |
| value | The current Value of a field |
| start   | The starting bit of a field |
| end   | The ending bit of a field |
| length   | The length of a field |
| size (TODO)  | used by the encoder to set the value of a length field on size of another field |
